# aws-docs-mcp

An stdio MCP server that proxies to the AWS MCP Server, or any other MCP
Streamable HTTP endpoint protected by SigV4. It is a single-binary Rust
replacement for `uvx mcp-proxy-for-aws <endpoint>`.

The server reads newline-delimited JSON-RPC from stdin. It signs each message
with SigV4, POSTs it to the endpoint, and writes the replies to stdout, one per
line. Diagnostics go to stderr. When stdin closes, it ends the upstream
sessions with a `DELETE`.

## Building

```sh
cargo test
cargo build --release   # target/release/aws-docs-mcp
```

## Usage

```sh
aws-docs-mcp <endpoint> [--service S] [--region R] [--profile P ...] [--metadata K=V ...] [--read-only]
```

| Option | Meaning |
| --- | --- |
| `<endpoint>` | `https://` URL; `http://` only for localhost |
| `--service`, `--region` | SigV4 scope; inferred from hosts like `aws-mcp.us-east-1.api.aws` |
| `--profile a b ...` | Signing profiles. The first is the default. With two or more, auth tools take an `aws_profile` argument |
| `--metadata K=V ...` | Merged into `params._meta` of every request; `AWS_REGION` is added by default |
| `--read-only` | Only exposes and allows tools with `readOnlyHint: true` |

Credentials come from the AWS SDK chain: environment keys, `~/.aws` profiles
(static keys, `role_arn`, web identity), and the ECS container endpoint.
`credential_process`, IAM Identity Center (SSO) and EC2 instance metadata are
not supported. `AWS_MCP_PROXY_PROFILES` (whitespace-separated) overrides
`--profile`.

Example MCP client configuration:

```json
{
  "mcpServers": {
    "aws": {
      "command": "/path/to/aws-docs-mcp",
      "args": ["https://aws-mcp.us-east-1.api.aws/mcp", "--metadata", "AWS_REGION=us-west-2"],
      "env": { "AWS_PROFILE": "dev" }
    }
  }
}
```

## License

AGPL-3.0, see [LICENSE](LICENSE).
