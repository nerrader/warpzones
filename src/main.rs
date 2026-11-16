use std::{
    collections::HashMap,
    env::current_exe,
    fs::{self, OpenOptions},
    io::Write,
    path::{self, Path, PathBuf},
    process::Command,
};

use clap::{Parser, Subcommand};
use colored::Colorize;
use directories::ProjectDirs;
use thiserror::Error;

/// A CLI tool to create "warpzones" around your command line filesystem.
#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    /// Enables verbose logging.
    #[arg(short, long)]
    verbose: bool,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Adds a warpzone with the specified path.
    Add { name: String, path: PathBuf },
    /// Removes a warpzone with the name.
    Delete { name: String },
    /// Updates a warpzone's path with the name.
    Update { name: String, path: PathBuf },
    /// Lists all warpzones with their paths.
    List {
        #[arg(short, long, help = "Gets the path of a specific warpzone")]
        warpzone: Option<String>,
    },
    /// Clears all warpzones.
    Clear,
    /// Initializes your shell configuration to accept warp as a command.
    /// This is required to actually warp.
    Init {
        #[arg(help = "Shell to configure. Supported: ps, ps7")]
        shell: String,
    },
}

#[derive(Debug, Error)]
enum WarpError {
    #[error("user error: {0}")]
    User(String),

    #[error("internal error: {0}")]
    Internal(String),
}

fn main() {
    if let Err(error) = run_program() {
        match error {
            WarpError::User(message) => {
                eprintln!("{}", format!("user error: {}", message).red());
            }
            WarpError::Internal(message) => {
                eprintln!("{}", format!("internal error: {}", message).red());
            }
        }
    }
}

type Warpzones = HashMap<String, PathBuf>;
fn run_program() -> Result<(), WarpError> {
    let cli = Cli::parse();

    let data_dir = ProjectDirs::from("com", "nerrader", "warpzones")
        .ok_or_else(|| {
            WarpError::Internal(String::from("could not determine project directories"))
        })?
        .data_local_dir()
        .to_path_buf();

    fs::create_dir_all(&data_dir).map_err(|error| {
        WarpError::Internal(format!("could not create project directories: {error}"))
    })?;

    let warpzone_path = data_dir.join("warpzones.json");
    if cli.verbose {
        println!("you enabled verbose logging! which does nothing right now.")
    }

    let mut warpzones = load_warpzones(&warpzone_path)?;

    match cli.command {
        Some(Commands::Add { name, path }) => add_warpzone(name, path, &mut warpzones)?,
        Some(Commands::Delete { name }) => delete_warpzone(name, &mut warpzones)?,
        Some(Commands::Update { name, path }) => update_warpzone(name, path, &mut warpzones)?,
        Some(Commands::List { warpzone }) => list_warpzones(&warpzones, warpzone)?,
        Some(Commands::Clear) => {
            warpzones.clear();
            println!("{}", "cleared all warpzones!".green())
        }
        Some(Commands::Init { shell }) => init_shell(shell)?,
        None => {}
    }
    save_warpzones(&warpzone_path, &warpzones)?;
    Ok(())
}

fn add_warpzone(name: String, path: PathBuf, warpzones: &mut Warpzones) -> Result<(), WarpError> {
    // Adds a warpzone by its name and path to the mutable warpzones hashmap.
    let absolute_path = path::absolute(&path).map_err(|error| {
        WarpError::Internal(format!(
            "could not get absolute path of {}: {}",
            path.display(),
            error
        ))
    })?;

    match path.try_exists() {
        Ok(true) => (),
        Ok(false) => {
            return Err(WarpError::User(format!(
                "inputted path does not exist: {}",
                path.display()
            )));
        }
        Err(error) => {
            return Err(WarpError::Internal(format!(
                "error checking path: {}",
                error
            )));
        }
    }

    if warpzones.contains_key(&name) {
        return Err(WarpError::User(format!(
            "there is already a warpzone named {}",
            name
        )));
    }
    warpzones.insert(name.clone(), absolute_path.clone());
    println!(
        "{}",
        format!("added {} warpzone: {}", name, absolute_path.display()).green()
    );
    Ok(())
}

fn update_warpzone(
    name: String,
    path: PathBuf,
    warpzones: &mut Warpzones,
) -> Result<(), WarpError> {
    // Updates a warpzone path by its name
    let absolute_path = path::absolute(&path).map_err(|error| {
        WarpError::Internal(format!(
            "could not get absolute path of {}: {}",
            path.display(),
            error
        ))
    })?;

    if !warpzones.contains_key(&name) {
        return Err(WarpError::User(format!(
            "there is no warpzone called {}",
            name
        )));
    }
    // basically overwrites the old value
    warpzones.insert(name.clone(), absolute_path.clone());
    println!(
        "{}",
        format!("updated {} warpzone: {}", name, absolute_path.display()).green()
    );
    Ok(())
}

fn delete_warpzone(name: String, warpzones: &mut Warpzones) -> Result<(), WarpError> {
    // Deletes a warpzone by its name.
    match warpzones.remove(&name) {
        Some(_) => println!(
            "{}",
            format!("successfully deleted {} warpzone", name).green()
        ),
        None => return Err(WarpError::User(format!("warpzone {} doesn't exist", name))),
    }
    Ok(())
}

fn save_warpzones(path: &Path, warpzones: &Warpzones) -> Result<(), WarpError> {
    // Writes the warpzones hashmap to a JSON file.
    let json = serde_json::to_string_pretty(&warpzones).map_err(|error| {
        WarpError::Internal(format!(
            "could not serialize warpzones to JSON file {}: {}",
            path.display(),
            error
        ))
    })?;
    fs::write(path, json).map_err(|_| {
        WarpError::Internal({ format!("could not write to json file {}", path.display()) })
    })?;
    Ok(())
}

fn load_warpzones(path: &Path) -> Result<Warpzones, WarpError> {
    // Loads the warpzones hashmap from a JSON file.
    let contents = fs::read_to_string(path).map_err(|error| {
        WarpError::Internal(format!(
            "could not read json from file {}: {}",
            path.display(),
            error
        ))
    })?;
    let warpzones = serde_json::from_str(&contents).map_err(|error| {
        WarpError::Internal(format!("could not parse json from json string: {}", error))
    })?;

    Ok(warpzones)
}

fn list_warpzones(
    warpzones: &Warpzones,
    specific_warpzone: Option<String>,
) -> Result<(), WarpError> {
    // Lists the warpzones in (name => path) format.
    // If specific_warpzone is a real name in warpzones, only prints the path.
    // Though that option should only be used for the the warp in init.
    if let Some(warpzone_name) = specific_warpzone {
        match warpzones.get(&warpzone_name) {
            Some(path) => println!("{}", path.display()),
            None => {
                return Err(WarpError::User(format!(
                    "warpzone {} does not exist",
                    warpzone_name
                )));
            }
        }
        return Ok(());
    }
    for (name, path) in warpzones {
        println!("{} => {}", name, path.display())
    }
    Ok(())
}

fn init_shell(shell: String) -> Result<(), WarpError> {
    // Matches the shell to a specific init function.
    match shell.as_str() {
        "ps" => init_powershell("powershell"),
        "ps7" => init_powershell("pwsh"),
        _ => Err(WarpError::User(format!(
            "{} is not supported, use --help menu to check supported shells",
            shell
        ))),
    }?;
    Ok(())
}

// TODO: Refactor this function to make it more readable
fn init_powershell(shell_type: &str) -> Result<(), WarpError> {
    // Initializes the 'warp' command for powershell and ps7
    let powershell_output = Command::new(shell_type)
        .args(["-NoProfile", "-Command", "$PROFILE"])
        .output()
        .map_err(|error| WarpError::Internal(format!("failed to execute powershell: {}", error)))?;

    let profile = String::from_utf8_lossy(&powershell_output.stdout)
        .trim()
        .to_string();

    let mut file = OpenOptions::new()
        .append(true)
        .create(true)
        .open(&profile)
        .map_err(|error| {
            WarpError::Internal(format!(
                "failed to open powershell profile {}: {}",
                profile, error
            ))
        })?;

    let mut profile_contents = fs::read_to_string(&profile).map_err(|error| {
        WarpError::Internal(format!(
            "failed to read powershell profile {}: {}",
            profile, error
        ))
    })?;

    let exe_path = current_exe().map_err(|error| {
        WarpError::Internal(format!("failed to determine executable path: {}", error))
    })?;

    let start_marker = "# WARPZONE BLOCK START";
    let end_marker = "# WARPZONE BLOCK END";

    let warp_function = format!(
        r#"{}
function warp ($warpzone) {{

    $path = & "{}" list --warpzone $warpzone

    if ($LASTEXITCODE -eq 0 -and $path -is [string]) {{
        Set-Location $path.Trim()
    }}
}}
{}"#,
        start_marker,
        exe_path.display(),
        end_marker
    );

    let start_marker_index = profile_contents.find(start_marker);
    let end_marker_index = profile_contents.find(end_marker);

    if let (Some(start), Some(end_offset)) = (start_marker_index, end_marker_index) {
        let end = end_offset + end_marker.len();
        profile_contents.replace_range(start..end, &warp_function);

        fs::write(&profile, &profile_contents).map_err(|error| {
            WarpError::Internal(format!("failed to update powershell profile: {}", error))
        })?;

        return Ok(());
    }

    // Added newlines at the start for readability.
    writeln!(file, "\n\n{}", warp_function).map_err(|error| {
        WarpError::Internal(format!("failed to write powershell profile: {}", error))
    })?;

    Ok(())
}
