//! Test helper: the same server as `muster mcp --communicator`, so the broker's own tests can
//! start it without the `muster` binary.

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::process::ExitCode {
    match muster_broker::mcp::serve_from_env().await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("muster mcp: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
