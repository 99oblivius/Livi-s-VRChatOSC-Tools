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
use rosc::{OscMessage, OscPacket, OscType};
use tokio::{
    self,
    sync::{oneshot, Mutex},
};
use vrchat_osc::{
    models::{OscNode, OscRootNode, OscValue},
    Error, OscQuery, ServiceType, VRChatOSC,
};

mod osc_inputs;
use osc_inputs::*;

fn in_percent_range(val: f64, percent: f64) -> bool {
    let lower = (percent - 0.5) / 100.0 - f64::EPSILON;
    let upper = (percent + 0.5) / 100.0 + f64::EPSILON;
    val >= lower && val < upper
}

async fn osc_button(
    client: &VRChatOSC,
    button: OscButton,
    state: rosc::OscType,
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

async fn osc_click(client: &VRChatOSC, lock: &Mutex<()>) -> Result<(), Error> {
    let _guard = lock.lock().await;
    osc_button(&client, OscButton::Use(Side::Left), rosc::OscType::Int(1)).await?;
    tokio::time::sleep(tokio::time::Duration::from_millis(15)).await;
    osc_button(&client, OscButton::Use(Side::Left), rosc::OscType::Int(0)).await?;
    tokio::time::sleep(tokio::time::Duration::from_millis(15)).await;
    Ok(())
}

async fn clicker(
    client: &VRChatOSC,
    lock: &Mutex<()>,
    rx: tokio::sync::oneshot::Receiver<()>,
) -> Result<(), Error> {
    let rx = rx.fuse();
    pin_mut!(rx);

    async fn process() {
        tokio::time::sleep(Duration::from_millis(2500)).await;
    }

    loop {
        let task = process().fuse();
        pin_mut!(task);
        select! {
            _ = &mut rx => { break; }
            _ = task => { }
        }
    }
    log::info!("Loop Ending");
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    env_logger::builder()
        .filter_level(log::LevelFilter::Info)
        .init();

    let click_mutex: Arc<Mutex<()>> = Arc::new(Mutex::new(()));

    let vrchat_osc = VRChatOSC::new().await?;
    let enabled = Arc::new(AtomicBool::new(false));

    // on_connect closure
    vrchat_osc
        .on_connect({
            let enabled = enabled.clone();
            let vrchat_osc = vrchat_osc.clone();
            move |res| match res {
                ServiceType::Osc(name, addr) => {
                    log::info!("Connected to OSC server: {} at {}", name, addr);
                    let vrchat_osc = vrchat_osc.clone();
                    tokio::spawn(async move {
                        vrchat_osc
                            .send_to_addr(
                                OscPacket::Message(OscMessage {
                                    addr: "/avatar/parameters/VRChatOSC".to_string(),
                                    args: vec![rosc::OscType::String("Connected".to_string())],
                                }),
                                addr,
                            )
                            .await
                            .unwrap();
                        log::info!("Sent message to OSC server.");
                    });
                }
                ServiceType::OscQuery(name, addr) => {
                    log::info!("Connected to OSCQuery server: {} at {}", name, addr);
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
                            let is_enabled = in_percent_range(val, 13.0);
                            enabled.store(is_enabled, Ordering::Relaxed);
                            log::info!("Enable set to {:?}", is_enabled);
                        } else {
                            log::info!("Avatar does not have a Booba parameter!");
                        }
                    });
                }
            }
        })
        .await;

    // register closure
    vrchat_osc
        .register("clicker_enable", OscRootNode::new().with_avatar(), {
            let enabled = enabled.clone();
            move |packet| {
                if let OscPacket::Message(msg) = packet {
                    if msg.addr == "/avatar/parameters/Booba" {
                        if let Some(rosc::OscType::Float(val)) = msg.args.get(0) {
                            let val_f64 = *val as f64;
                            let new_enabled = in_percent_range(val_f64, 13.0);
                            let old_enabled = enabled.swap(new_enabled, Ordering::Relaxed);

                            if old_enabled != new_enabled {
                                log::info!("Enabled bool set to {:?}", new_enabled);
                            }
                        }
                    }
                }
            }
        })
        .await?;

    log::info!("Waiting for Booba!");

    let (tx, rx) = oneshot::channel();
    tokio::spawn(async move {
        tokio::signal::ctrl_c().await.unwrap();
        let _ = tx.send(());
    });

    let clicker_vrchat_osc = vrchat_osc.clone();
    tokio::spawn(async move {
        clicker(&clicker_vrchat_osc, &click_mutex, rx)
            .await
            .unwrap()
    })
    .await?;

    vrchat_osc.shutdown().await?;
    Ok(())
}