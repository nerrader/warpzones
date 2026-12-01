use crate::error::WarpError;
use std::{env::current_exe, fs, io::ErrorKind, path::PathBuf, process::Command};

const START_MARKER: &str = "# WARPZONE BLOCK START";
const END_MARKER: &str = "# WARPZONE BLOCK END";

/// Initializes the powershell profile to be able to execute 'warp command'
/// # Arguments
/// - shell_type: Only accepts 'powershell' for PS5.1 and 'pwsh' for PS7+
pub fn init_profile(shell_type: &str) -> Result<(), WarpError> {
    let profile = get_profile_path(shell_type)?;

    let profile_contents = match fs::read_to_string(&profile) {
        Ok(contents) => contents,
        // let it write to profile to create the file later
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => Err(WarpError::Internal(format!(
            "failed to read powershell profile {}: {}",
            profile.display(),
            error
        )))?,
    };

    let exe_path = current_exe().map_err(|error| {
        WarpError::Internal(format!("failed to determine executable path: {}", error))
    })?;

    let warp_function = format!(
        r#"{}
function warp ($warpzone) {{

    $path = & "{}" list --warpzone $warpzone

    if ($LASTEXITCODE -eq 0 -and $path -is [string]) {{
        Set-Location $path.Trim()
    }}
}}
{}"#,
        START_MARKER,
        exe_path.display(),
        END_MARKER
    );

    let new_contents: String = update_contents(profile_contents, &warp_function)?;
    fs::write(&profile, new_contents).map_err(|error| {
        WarpError::Internal(format!("failed to write powershell profile: {}", error))
    })?;

    Ok(())
}

fn get_profile_path(command: &str) -> Result<PathBuf, WarpError> {
    let powershell_output = Command::new(command)
        .args(["-NoProfile", "-Command", "$PROFILE"])
        .output()
        .map_err(|error| WarpError::Internal(format!("failed to execute powershell: {}", error)))?;

    let profile = String::from_utf8_lossy(&powershell_output.stdout)
        .trim()
        .to_string();

    if profile.is_empty() {
        return Err(WarpError::Internal(
            "powershell returned an empty profile path".to_string(),
        ));
    }

    Ok(PathBuf::from(profile))
}

fn update_contents(mut profile_contents: String, warp_function: &str) -> Result<String, WarpError> {
    match (
        profile_contents.find(START_MARKER),
        profile_contents.find(END_MARKER),
    ) {
        (Some(start), Some(end_offset)) if end_offset > start => {
            let end = end_offset + END_MARKER.len();
            profile_contents.replace_range(start..end, warp_function);
        }
        (None, None) => {
            // extra newline for aesthetics
            profile_contents.push('\n');
            profile_contents.push_str(warp_function);
        }
        _ => {
            return Err(WarpError::Internal(
                "improper start/end markers in powershell profile.".to_string(),
            ));
        }
    }
    Ok(profile_contents)
}
