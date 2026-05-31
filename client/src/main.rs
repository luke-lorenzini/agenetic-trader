use std::borrow::Cow;

use anyhow::Result;
use dotenv::dotenv;
use rig::{
    agent::Agent,
    client::{CompletionClient, ProviderClient},
    completion::Prompt,
    providers::anthropic::{self, completion::CompletionModel},
};
use rmcp::{
    model::CallToolRequestParam,
    service::ServiceExt,
    transport::{ConfigureCommandExt, TokioChildProcess},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::{
    io::{self, AsyncBufReadExt, BufReader},
    process::Command,
};
use tokio::{join, spawn, sync::mpsc::channel};

#[derive(Debug, Deserialize, JsonSchema, Serialize)]
struct Tool<T> {
    #[schemars(description = "The tool to use")]
    tool: String,
    #[schemars(description = "A list of arguments")]
    arguments: Option<T>,
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenv().ok();
    // Setup a listener for the UI.
    let (tx, mut rx) = channel(100);
    let user_io_handle = spawn(async move {
        let stdin = BufReader::new(io::stdin());
        let mut lines = stdin.lines();

        // Exit on 'exit'.
        while let Ok(Some(line)) = lines.next_line().await {
            if line.contains("exit") {
                break;
            }
            if tx.send(line).await.is_err() {
                break;
            }
        }
    });

    // Launch the MCP server as a child process.
    let service = ()
        .serve(TokioChildProcess::new(Command::new("cargo").configure(
            |cmd| {
                cmd.arg("run").arg("--bin").arg("server");
            },
        ))?)
        .await?;

    let _server_info = service.peer_info();
    let _tools = service.list_tools(Option::default()).await?;
    let agent = start_agent();

    while let Some(user_input) = rx.recv().await {

        /// Cecilia: maybe using agent.chat is better so that you can save chat_history: Vec<Message>,
        let response = agent.prompt(user_input).await?;
        println!("response: {response}");

        let tool: serde_json::Map<String, Value> = serde_json::from_str(&response)?;
        println!("tool: {tool:?}");

        match tool.get("tool").and_then(|v| v.as_str()) {
            Some(name_of_tool) => {
                // println!("name_of_tool: {name_of_tool}");
                let arguments = tool.get("arguments").cloned();
                // println!("arguments: {arguments:?}");
                let arguments = match arguments {
                    Some(Value::Null) | None => None,
                    Some(v) => v.as_object().cloned(),
                };
                // println!("arguments: {arguments:?}");

                let result = service
                    .call_tool(CallToolRequestParam {
                        name: Cow::Owned(name_of_tool.to_string()),
                        arguments,
                    })
                    .await;
                // println!("Result: {result:#?}");
                match result {
                    Ok(r) => {
                        let x = r
                            .content
                            .first()
                            .unwrap()
                            .raw
                            .as_text()
                            .unwrap()
                            .text
                            .clone();
                        println!("{x}");
                    }
                    Err(_) => println!("An error occurred"),
                }
            }
            None => println!("Unknown tool, please retry"),
        }
    }

    let _res = join!(user_io_handle);

    // Gracefully close the connection
    service.cancel().await?;

    Ok(())
}

fn start_agent() -> Agent<CompletionModel> {
    /// Cecilia: instead of just a tool router, this chatbot should be able to handle normal conversation as well
    ///      now when i say "hello" it just say response: { "tool": null, "arguments": null }
    ///      I see what you're going in just implementing the required functions but 
    ///      intuitively these dependencies allows you to build a system where tool calling is a subset of normal convo
    let claude = anthropic::Client::from_env();

    /// Cecilia: Instead of listing tool in prompt u can use this:
    ///     https://github.com/0xPlaygrounds/rig/blob/1d9b41bf91b6390a8de866f61ee149382fbc7cc7/rig-core/src/agent/builder.rs#L123  
    claude
        .agent(anthropic::CLAUDE_4_OPUS)
        .preamble(
            r#"
            You are a tool router.
            Given a user request, respond ONLY with JSON object, no code fences, no appending .eth 
            don't explain your answer, just provide the json to addresses like:
            { "tool": "<tool_name>", "arguments": <args|null> }
            Valid tools: transfer, balance_in_eth, balance_in_usdc, confirm_uniswap_v2_deployed
        "#,
        )
        .temperature(0.0)
        .build()
}
