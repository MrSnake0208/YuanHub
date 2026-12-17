#[tokio::main]
async fn main() -> std::process::ExitCode {
    std::panic::set_hook(Box::new(|_| eprintln!("Retention operation stopped.")));
    let args: Vec<_> = std::env::args().skip(1).collect();
    match yuanhub_server::media::feedback_retention(&args).await {
        Ok(message) => { println!("{message}"); std::process::ExitCode::SUCCESS }
        Err(_) => {
            eprintln!("Retention operation stopped. Recheck the inventory before retrying.");
            std::process::ExitCode::FAILURE
        }
    }
}
