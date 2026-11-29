// Device/provider flow adapted from nab138/iloader (MIT); see THIRD_PARTY.md.
use crate::{error::AppError, i18n};
use idevice::{
    IdeviceError, IdeviceService,
    lockdown::LockdownClient,
    provider::UsbmuxdProvider,
    usbmuxd::{Connection, UsbmuxdAddr, UsbmuxdConnection, UsbmuxdDevice},
};
use serde::Serialize;
use std::{collections::HashSet, future::Future, time::Duration};

const DISCOVERY_DEADLINE: Duration = Duration::from_secs(20);
const PER_DEVICE_PROBE: Duration = Duration::from_secs(5);

fn device_timeout_error() -> AppError {
    AppError::new(
        "device_timeout",
        i18n::pick(
            "iPhone не ответил. Проверьте подключение и разблокировку устройства.",
            "iPhone не відповів. Перевірте підключення та розблокування пристрою.",
            "iPhone did not respond. Check the connection and make sure the device is unlocked.",
        ),
    )
}

fn service_unavailable_error() -> AppError {
    AppError::new(
        "apple_device_service",
        i18n::pick(
            "Служба Apple Mobile Device недоступна. Проверьте установленный iTunes и службу Apple Mobile Device Service.",
            "Служба Apple Mobile Device недоступна. Перевірте встановлений iTunes і службу Apple Mobile Device Service.",
            "Apple Mobile Device service is unavailable. Verify iTunes and Apple Mobile Device Service are running.",
        ),
    )
}

async fn bounded<F, T>(deadline: Duration, work: F) -> Result<T, AppError>
where
    F: Future<Output = Result<T, AppError>>,
{
    tokio::time::timeout(deadline, work)
        .await
        .map_err(|_| device_timeout_error())?
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub name: String,
    pub udid: String,
    pub version: String,
    pub connection_type: &'static str,
}

fn device_error() -> AppError {
    AppError::new(
        "device",
        i18n::pick(
            "iPhone недоступен. Подключите USB или Wi-Fi-синхронизацию, разблокируйте iPhone и подтвердите доверие компьютеру.",
            "iPhone недоступний. Підключіть USB або Wi-Fi-синхронізацію, розблокуйте iPhone і підтвердьте довіру компʼютеру.",
            "iPhone is unavailable. Connect via USB or Wi-Fi sync, unlock it, and tap Trust This Computer.",
        ),
    )
}

fn map_idevice_error(error: IdeviceError) -> AppError {
    match error {
        IdeviceError::DeviceLocked => AppError::new(
            "device_locked",
            i18n::pick(
                "iPhone заблокирован. Разблокируйте экран и повторите.",
                "iPhone заблокований. Розблокуйте екран і повторіть.",
                "iPhone is locked. Unlock the screen and try again.",
            ),
        ),
        IdeviceError::InvalidHostID
        | IdeviceError::SessionInactive
        | IdeviceError::GetProhibited => AppError::new(
            "device_trust",
            i18n::pick(
                "iPhone не доверяет этому компьютеру. Разблокируйте iPhone, переподключите USB и нажмите «Доверять».",
                "iPhone не довіряє цьому компʼютеру. Розблокуйте iPhone, перепідключіть USB і натисніть «Довіряти».",
                "iPhone does not trust this computer. Unlock it, reconnect USB, and tap Trust.",
            ),
        ),
        IdeviceError::Timeout => device_timeout_error(),
        IdeviceError::DeviceNotFound => AppError::new(
            "device_absent",
            i18n::pick(
                "Выбранный iPhone отключён. Обновите список устройств.",
                "Вибраний iPhone відключено. Оновіть список пристроїв.",
                "Selected iPhone is disconnected. Refresh the device list.",
            ),
        ),
        IdeviceError::Usbmuxd(_) => service_unavailable_error(),
        _ => device_error(),
    }
}

fn connection_label(connection: &Connection) -> Option<&'static str> {
    match connection {
        Connection::Usb => Some("USB"),
        Connection::Network(_) => Some("Wi-Fi"),
        Connection::Unknown(_) => None,
    }
}

/// Orders USB before Wi-Fi so physical cables are always preferred over network links.
fn order_supported_devices(devices: Vec<UsbmuxdDevice>) -> Vec<UsbmuxdDevice> {
    let mut usb = Vec::new();
    let mut network = Vec::new();
    for device in devices {
        match device.connection_type {
            Connection::Usb => usb.push(device),
            Connection::Network(_) => network.push(device),
            Connection::Unknown(_) => {}
        }
    }
    usb.extend(network);
    usb
}

fn pick_preferred_device(devices: Vec<UsbmuxdDevice>, udid: &str) -> Option<UsbmuxdDevice> {
    order_supported_devices(devices)
        .into_iter()
        .find(|device| device.udid == udid)
}

pub async fn list() -> Result<Vec<DeviceInfo>, AppError> {
    bounded(DISCOVERY_DEADLINE, list_inner()).await
}

async fn probe_device(
    device: &UsbmuxdDevice,
    addr: &UsbmuxdAddr,
) -> Result<(String, String), AppError> {
    let provider = device.to_provider(addr.clone(), "iReSign");
    let mut lockdown = LockdownClient::connect(&provider)
        .await
        .map_err(map_idevice_error)?;
    let name = lockdown
        .get_value(Some("DeviceName"), None)
        .await
        .map_err(map_idevice_error)?;
    let version = lockdown
        .get_value(Some("ProductVersion"), None)
        .await
        .map_err(map_idevice_error)?;
    let (Some(name), Some(version)) = (name.as_string(), version.as_string()) else {
        return Err(device_error());
    };
    Ok((name.to_string(), version.to_string()))
}

async fn list_inner() -> Result<Vec<DeviceInfo>, AppError> {
    let mut mux = UsbmuxdConnection::default()
        .await
        .map_err(|_| service_unavailable_error())?;
    let devices = order_supported_devices(mux.get_devices().await.map_err(map_idevice_error)?);
    let addr = UsbmuxdAddr::from_env_var().map_err(|_| device_error())?;
    let mut result = Vec::new();
    let mut seen_udids = HashSet::new();
    let mut first_error = None;
    for device in devices {
        let Some(label) = connection_label(&device.connection_type) else {
            continue;
        };
        if seen_udids.contains(&device.udid) {
            continue;
        }
        match tokio::time::timeout(PER_DEVICE_PROBE, probe_device(&device, &addr)).await {
            Ok(Ok((name, version))) => {
                seen_udids.insert(device.udid.clone());
                result.push(DeviceInfo {
                    name,
                    version,
                    udid: device.udid,
                    connection_type: label,
                });
            }
            Ok(Err(err)) => {
                first_error.get_or_insert(err);
            }
            Err(_) => {
                first_error.get_or_insert_with(device_timeout_error);
            }
        }
    }
    if result.is_empty()
        && let Some(error) = first_error
    {
        return Err(error);
    }
    Ok(result)
}

pub async fn provider(udid: &str) -> Result<UsbmuxdProvider, AppError> {
    bounded(DISCOVERY_DEADLINE, provider_inner(udid)).await
}

async fn provider_inner(udid: &str) -> Result<UsbmuxdProvider, AppError> {
    let mut mux = UsbmuxdConnection::default()
        .await
        .map_err(map_idevice_error)?;
    let devices = mux.get_devices().await.map_err(map_idevice_error)?;
    let device = pick_preferred_device(devices, udid).ok_or_else(|| {
        AppError::new(
            "device_absent",
            i18n::pick(
                "Выбранный iPhone отключён. Проверьте подключение USB или Wi-Fi.",
                "Вибраний iPhone відключено. Перевірте підключення USB або Wi-Fi.",
                "Selected iPhone is disconnected. Check the USB or Wi-Fi connection.",
            ),
        )
    })?;
    let addr = UsbmuxdAddr::from_env_var().map_err(|_| device_error())?;
    Ok(device.to_provider(addr, "iReSign"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn stalled_discovery_is_bounded_without_device_access() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let result = runtime.block_on(bounded(
            Duration::from_millis(5),
            std::future::pending::<Result<(), AppError>>(),
        ));
        assert_eq!(result.unwrap_err().code, "device_timeout");
    }

    #[test]
    fn usb_connection_is_preferred_over_network_for_same_udid() {
        let wifi = UsbmuxdDevice {
            connection_type: Connection::Network(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50))),
            udid: "same-udid".into(),
            device_id: 1,
        };
        let usb = UsbmuxdDevice {
            connection_type: Connection::Usb,
            udid: "same-udid".into(),
            device_id: 2,
        };
        let picked = pick_preferred_device(vec![wifi, usb], "same-udid").unwrap();
        assert_eq!(picked.device_id, 2);
        assert!(matches!(picked.connection_type, Connection::Usb));
    }
}
