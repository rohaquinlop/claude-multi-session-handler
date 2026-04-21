mod account;
mod claude;
mod config;
mod credentials;
mod profile;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "cmshandler", version, about = "Claude Multi-Session Handler — switch between Claude accounts instantly")]
struct Cli {
    /// Switch to this profile alias and exec claude with remaining args
    #[arg(long, global = true)]
    alias: Option<String>,

    /// Arguments passed through to claude
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    args: Vec<String>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Add a new profile by authenticating as a new Claude account
    Add {
        #[arg(long)]
        alias: String,
    },
    /// Remove an existing profile
    Remove {
        #[arg(long)]
        alias: String,
    },
    /// List all configured profiles
    List,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Add { alias }) => profile::cmd_add(&alias),
        Some(Commands::Remove { alias }) => profile::cmd_remove(&alias),
        Some(Commands::List) => profile::cmd_list(),
        None => {
            if let Some(alias) = cli.alias {
                profile::cmd_switch(&alias, &cli.args)
            } else {
                profile::cmd_interactive(&cli.args)
            }
        }
    }
}
