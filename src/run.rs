const MESSAGE: &str = "[+] RUN";

pub fn run() {
    println!("{MESSAGE}");
    tracing::info!("{MESSAGE}");
}
