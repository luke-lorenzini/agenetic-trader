use anyhow::Result;
use rmcp::{ServiceExt, transport::stdio};
use server::Counter;

#[tokio::main]
async fn main() -> Result<()> {
    let url = "http://localhost:8545";
    let service = Counter::new(url)
        .await?
        .serve(stdio())
        .await
        .inspect_err(|e| {
            println!("Error starting server: {e}");
        })?;
    service.waiting().await?;

    Ok(())
}
