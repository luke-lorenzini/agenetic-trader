use dotenv::dotenv;
use rig::{
    client::{CompletionClient, ProviderClient},
    completion::Prompt,
    providers::anthropic,
};
use rmcp::{
    ClientHandler,
    ErrorData,
    // Service
    model::{
        CallToolRequestParam,
        CreateMessageRequestParam,
        CreateMessageResult,
        // GetPromptRequestParam
    },
    service::{RequestContext, ServiceExt},
    transport::{ConfigureCommandExt, TokioChildProcess},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::{
    io::{self, AsyncBufReadExt, BufReader},
    process::Command,
    // sync::mpsc::Sender,
};
use tokio::{
    // io::stdin,
    join,
    spawn,
    sync::mpsc::channel,
};

#[derive(Clone, Debug, Default)]
pub struct SamplingDemoClient;

impl SamplingDemoClient {
    fn thing(&self) {}
}

impl ClientHandler for SamplingDemoClient {
    async fn create_message(
        &self,
        _params: CreateMessageRequestParam,
        _context: RequestContext<rmcp::RoleClient>,
    ) -> Result<CreateMessageResult, ErrorData> {
        self.thing();
        todo!()
    }
}

#[derive(Debug, Deserialize, Serialize)]
struct Tool {
    tool: String,
    arguments: Option<Value>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok();
    let (tx, mut rx) = channel(100);
    let user_io_handle = spawn(async move {
        // let mut user_input = String::new();
        // println!("uinput");
        // loop {
        //     user_input.clear();
        //     print!("What would you like to do today? ");
        //     let _ = stdout().flush();
        //     stdin()
        //         .read_line(&mut user_input)
        //         .expect("Did not enter a correct string");
        //     if user_input.contains("exit") {
        //         break;
        //     }

        //     // println!("{s}");
        //     // if let Some('\n') = s.chars().next_back() {
        //     //     s.pop();
        //     // }
        //     // if let Some('\r') = s.chars().next_back() {
        //     //     s.pop();
        //     // }
        //     // println!("You typed: {}", s);

        //     tx.send(user_input.clone()).await.unwrap();
        // }

        let stdin = BufReader::new(io::stdin());
        let mut lines = stdin.lines();

        while let Ok(Some(line)) = lines.next_line().await {
            if line.contains("exit") {
                break;
            }
            if tx.send(line).await.is_err() {
                break;
            }
        }
    });

    // let servers_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
    //     .parent()
    //     .expect("CARGO_MANIFEST_DIR is not set")
    //     .join("servers");
    // let client = SamplingDemoClient;
    // let service = client
    let service = ()
        .serve(TokioChildProcess::new(Command::new("cargo")
            .configure(
                |cmd| {
                    cmd.arg("run")
                        .arg("--bin")
                        .arg("server")
            //             .arg("--example")
            //             .arg("servers_sampling_stdio")
            //             .current_dir(servers_dir)
                    ;
                },
            )
        )?)
        .await
    //     // .inspect_err(|e| {
    //     //     tracing::error!("client error: {:?}", e);
    //     // })
        ?;

    // Get server information
    let _server_info = service.peer_info();
    // println!("Connected to server: {server_info:#?}");

    // List available tools
    let _tools = service.list_tools(Default::default()).await?;
    // println!("Available tools: {tools:#?}");

    let claude_handle = spawn(async move {
        let claude = anthropic::Client::from_env();

        let agent = claude
            .agent(anthropic::CLAUDE_4_OPUS)
            // .preamble("You are helpful")
            .preamble(
                r#"
            You are a tool router.
            Given a user request, respond ONLY with JSON object, no code fences like:
            { "tool": "<tool_name>", "arguments": <args|null> }
            Valid tools: increment, get
        "#,
            )
            // .temperature(0.7)
            .temperature(0.0)
            .build();
        while let Some(user_input) = rx.recv().await {
            println!("user input: {user_input:?}");
            let response = agent.prompt(user_input.clone()).await.unwrap();
            println!("response: {response}");

            let tool: Tool = serde_json::from_str(&response).unwrap();
            println!("{tool:?}");

            // Call a tool
            let result = service
                .call_tool(CallToolRequestParam {
                    name: tool.tool.into(),
                    arguments: None,
                })
                .await
                .unwrap();
            println!("Result: {result:#?}");
        }
    });

    let _res = join!(claude_handle, user_io_handle);

    // Gracefully close the connection
    // service.cancel().await?;

    Ok(())
}
