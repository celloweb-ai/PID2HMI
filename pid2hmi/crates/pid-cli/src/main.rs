use clap::Parser;
use anyhow::Result;

#[derive(Parser)]
#[command(name = "pid2hmi")]
#[command(about = "Conversor de P&ID DXF para telas de SDCD/SCADA")]
struct Cli {
    #[command(subcommand)]
    cmd: Commands,
}

#[derive(clap::Subcommand)]
enum Commands {
    Parse {
        #[arg(short, long)]
        input: String,
        #[arg(short, long)]
        output: String,
    },
    Convert {
        #[arg(short, long)]
        input: String,
        #[arg(short, long)]
        output: String,
        #[arg(short, long, default_value = "pivision")]
        target: String,
    },
    Report {
        #[arg(short, long)]
        model: String,
        #[arg(short, long)]
        output: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Commands::Parse { input, output } => {
            println!("Parse: {} -> {}", input, output);
        }
        Commands::Convert { input, output, target } => {
            println!("Convert: {} -> {} (target: {})", input, output, target);
        }
        Commands::Report { model, output } => {
            println!("Report: {} -> {}", model, output);
        }
    }
    Ok(())
}
