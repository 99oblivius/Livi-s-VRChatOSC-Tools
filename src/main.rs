use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

use env_logger;
use futures::{pin_mut, select, FutureExt};
use log;
use vrchat_osc::rosc::{OscMessage, OscPacket};
use tokio::{
    self,
    sync::{oneshot, Mutex},
};
use vrchat_osc::{
    models::{OscRootNode, OscValue},
    Error, ServiceType, VRChatOSC,
};
use num_traits::Float;

mod osc_inputs;
use osc_inputs::*;

fn in_percent_range<T>(val: T, percent: T) -> bool where T: Float {
    let half = T::from(0.5).unwrap();
    let hundred = T::from(100.0).unwrap();
    let lower = (percent - half) /hundred - T::epsilon();
    let upper = (percent + half) /hundred + T::epsilon();
    val >= lower && val < upper
}

async fn osc_button(
    client: &VRChatOSC,
    button: OscButton,
    state: vrchat_osc::rosc::OscType,
) -> Result<(), Error> {
    client
        .send(
            OscPacket::Message(OscMessage {
                addr: button.to_string(),
                args: vec![state],
            }),
            "VRChat-Client-*",
        )
        .await?;

    Ok(())
}

async fn osc_click(client: &VRChatOSC, lock: &Mutex<()>, delay: u64) -> Result<(), Error> {
    let _guard = lock.lock().await;
    osc_button(&client, OscButton::Use(Side::Right), vrchat_osc::rosc::OscType::Int(1)).await?;
    tokio::time::sleep(tokio::time::Duration::from_millis(delay / 2)).await;
    osc_button(&client, OscButton::Use(Side::Right), vrchat_osc::rosc::OscType::Int(0)).await?;
    tokio::time::sleep(tokio::time::Duration::from_millis(delay / 2)).await;
    Ok(())
}

async fn clicker(
    client: &VRChatOSC,
    lock: &Mutex<()>,
    enabled: &Arc<AtomicBool>,
    rx: tokio::sync::oneshot::Receiver<()>,
) -> Result<(), Error> {
    let rx = rx.fuse();
    pin_mut!(rx);

    let frequency: u64 = 25;
    let period: u64 = 1 / frequency * 1000;
    let delay: u64 = period;

    let process = || async {
        if enabled.load(Ordering::Relaxed) {
            osc_click(&client, &lock, delay).await.unwrap();
        }
        tokio::time::sleep(Duration::from_millis(period.abs_diff(delay))).await;
    };

    loop {
        let task = process().fuse();
        pin_mut!(task);
        select! {
            _ = &mut rx => { break; }
            _ = task => { }
        }
    }
    log::warn!("Loop Ending");
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    env_logger::builder()
        .filter_level(log::LevelFilter::Warn)
        .init();

    let vrchat_osc = VRChatOSC::new(None).await?;
    let enabled = Arc::new(AtomicBool::new(false));

    vrchat_osc
        .on_connect({
            let enabled = enabled.clone();
            let vrchat_osc = vrchat_osc.clone();
            move |res| match res {
                ServiceType::Osc(name, addr) => {
                    log::warn!("Connected to OSC server: {} at {}", name, addr);
                    let vrchat_osc = vrchat_osc.clone();
                    tokio::spawn(async move {
                        vrchat_osc
                            .send_to_addr(
                                OscPacket::Message(OscMessage {
                                    addr: "/avatar/parameters/VRChatOSC".to_string(),
                                    args: vec![vrchat_osc::rosc::OscType::String("Connected".to_string())],
                                }),
                                addr,
                            )
                            .await
                            .unwrap();
                        log::info!("Sent message to OSC server.");
                    });
                }
                ServiceType::OscQuery(name, addr) => {
                    log::warn!("Connected to OSCQuery server: {} at {}", name, addr);
                    let enabled = enabled.clone();
                    let vrchat_osc = vrchat_osc.clone();
                    tokio::spawn(async move {
                        let params = vrchat_osc
                            .get_parameter_from_addr("/avatar/parameters/Booba", addr)
                            .await
                            .unwrap();
                        if let Some(val) =
                            params
                                .value
                                .as_ref()
                                .and_then(|v| v.get(0))
                                .and_then(|val| match val {
                                    OscValue::Float(f) => Some(*f),
                                    _ => None,
                                })
                        {
                            let is_enabled = in_percent_range(val, 13.0f64);
                            enabled.store(is_enabled, Ordering::Relaxed);
                        } else {
                            log::warn!("Avatar does not have a Booba parameter!");
                        }
                    });
                }
            }
        })
        .await;

    vrchat_osc
        .register("clicker_enable", OscRootNode::new().with_avatar(), {
            let enabled = enabled.clone();
            move |packet| {
                if let OscPacket::Message(msg) = packet {
                    if msg.addr == "/avatar/parameters/Booba" {
                        if let Some(vrchat_osc::rosc::OscType::Float(val)) = msg.args.get(0) {
                            enabled.store(in_percent_range(*val, 13.0f32), Ordering::Relaxed);
                        }
                    }
                }
            }
        })
        .await?;

    let (tx, rx) = oneshot::channel();
    tokio::spawn(async move {
        tokio::signal::ctrl_c().await.unwrap();
        let _ = tx.send(());
    });

    let clicker_vrchat_osc = vrchat_osc.clone();
    let click_mutex: Arc<Mutex<()>> = Arc::new(Mutex::new(()));
    tokio::spawn(async move {
        clicker(&clicker_vrchat_osc, &click_mutex, &enabled, rx)
            .await
            .unwrap()
    })
    .await?;

    vrchat_osc.shutdown().await?;
    Ok(())
}
