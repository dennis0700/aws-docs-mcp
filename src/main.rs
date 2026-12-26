//! `aws-docs-mcp`: an stdio MCP server that proxies to a SigV4-protected AWS
//! endpoint.
//!
//! The Rust counterpart of `uvx mcp-proxy-for-aws <endpoint> [--metadata K=V]`:
//! every newline-delimited JSON-RPC message read from stdin is POSTed to the
//! Streamable HTTP endpoint, signed with SigV4, with metadata merged into
//! `params._meta`; the replies are written to stdout, one per line.
//! `--read-only` hides and blocks tools without `readOnlyHint: true`;
//! `--profile a b ...` lets auth tools pick the signing profile per call
//! (`aws_profile`), each non-default profile on its own backend session.
//! Configuration comes from argv (see [`cli`]); credentials come from the AWS
//! SDK chain over the environment and the shared profile files under `~/.aws`,
//! including role and web identity profiles (see [`sigv4`]). When stdin
//! closes, every live backend session is ended with a `DELETE`.

mod cli;
mod http;
mod proxy;
mod sigv4;
mod sse;

use std::{
    io::{self, BufRead, Write},
    process::ExitCode,
    time::SystemTime,
};

const USAGE: &str = "usage: aws-docs-mcp <endpoint> [--service S] [--region R] [--profile P ...] \
                     [--metadata K=V ...] [--read-only]";

/// Reads an environment variable; empty values count as unset.
fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "-V" || a == "--version") {
        println!("aws-docs-mcp {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let options = match cli::parse(&args, &env) {
        Ok(options) => options,
        Err(e) => {
            eprintln!("aws-docs-mcp: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };

    let mut session = proxy::Session::default();
    let mut credentials = sigv4::Cache::new(http::send);
    let mut stdout = io::stdout().lock();
    let mut status = ExitCode::SUCCESS;
    for line in io::stdin().lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(e) => {
                eprintln!("aws-docs-mcp: reading stdin: {e}");
                status = ExitCode::FAILURE;
                break;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let reply = proxy::handle(
            Ok(&options),
            &mut session,
            &line,
            &env,
            &mut credentials,
            SystemTime::now(),
            http::send,
        );
        if reply.is_empty() {
            continue;
        }
        if writeln!(stdout, "{reply}")
            .and_then(|()| stdout.flush())
            .is_err()
        {
            // The client is gone.
            break;
        }
    }

    // Like `terminate_on_close` in mcp-proxy-for-aws.
    proxy::shutdown(
        &options,
        &session,
        &env,
        &mut credentials,
        SystemTime::now(),
        http::send,
    );
    status
}
