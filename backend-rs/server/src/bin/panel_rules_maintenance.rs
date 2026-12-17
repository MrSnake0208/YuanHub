use std::process::ExitCode;
use yuanhub_server::catalogs::Panels;

#[tokio::main]
async fn main() -> ExitCode {
    std::panic::set_hook(Box::new(|_| eprintln!("Panel rule maintenance stopped.")));
    let args: Vec<_> = std::env::args().skip(1).collect();
    match Panels::maintenance(&args).await {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
