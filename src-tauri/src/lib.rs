mod redis_snapshot;

use redis_snapshot::{
    DashboardSnapshot, KeyDetails, fetch_key_details as load_key_details, fetch_snapshot,
};

#[tauri::command]
fn connect_and_fetch_snapshot(
    host: String,
    port: String,
    password: String,
) -> Result<DashboardSnapshot, String> {
    fetch_snapshot(&host, &port, &password)
}

#[tauri::command]
fn fetch_key_details(
    host: String,
    port: String,
    password: String,
    name: String,
) -> Result<KeyDetails, String> {
    load_key_details(&host, &port, &password, &name)
}

#[cfg(test)]
mod tests {
    use super::{connect_and_fetch_snapshot, fetch_key_details};

    #[test]
    fn command_surfaces_validation_errors() {
        let error =
            connect_and_fetch_snapshot(String::new(), "6379".into(), String::new()).unwrap_err();

        assert_eq!(error, "Host is required.");
    }

    #[test]
    fn key_details_command_requires_a_name() {
        let error = fetch_key_details(
            "127.0.0.1".into(),
            "6379".into(),
            String::new(),
            String::new(),
        )
        .unwrap_err();

        assert_eq!(error, "Key name is required.");
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            connect_and_fetch_snapshot,
            fetch_key_details
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
