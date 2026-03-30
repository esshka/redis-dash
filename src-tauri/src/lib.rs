mod redis_snapshot;

use redis_snapshot::{DashboardSnapshot, fetch_snapshot};

#[tauri::command]
fn connect_and_fetch_snapshot(
    host: String,
    port: String,
    password: String,
) -> Result<DashboardSnapshot, String> {
    fetch_snapshot(&host, &port, &password)
}

#[cfg(test)]
mod tests {
    use super::connect_and_fetch_snapshot;

    #[test]
    fn command_surfaces_validation_errors() {
        let error =
            connect_and_fetch_snapshot(String::new(), "6379".into(), String::new()).unwrap_err();

        assert_eq!(error, "Host is required.");
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![connect_and_fetch_snapshot])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
