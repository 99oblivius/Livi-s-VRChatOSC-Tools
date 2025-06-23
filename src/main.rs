use std::{
    sync::{atomic::{AtomicBool, Ordering}, Arc}, time::Duration
};

use vrchat_osc::{
    models::{OscNode, OscRootNode}, Error, ServiceType, VRChatOSC
};
use rosc::{
    OscMessage,
    OscPacket
};
use tokio::{self, sync::{oneshot, Mutex}};
use futures::{pin_mut, select, FutureExt};
use log;
use env_logger;

mod osc_inputs;
use osc_inputs::*;

async fn osc_button(client: &VRChatOSC, button: OscButton, state: rosc::OscType) -> Result<(), Error> {
    client.send(
        OscPacket::Message(OscMessage {
            addr: button.to_string(),
            args: vec![state],
        }),
        "VRChat-Client-*"
    ).await?;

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

async fn clicker(client: &VRChatOSC, lock: &Mutex<()>, rx: tokio::sync::oneshot::Receiver<()>) -> Result<(), Error> {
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
    };
    log::info!("Loop Ending");
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    env_logger::builder()
        .filter_level(log::LevelFilter::Debug)
        .init();

    let click_mutex: Arc<Mutex<()>> = Arc::new(Mutex::new(()));

    let vrchat_osc = VRChatOSC::new().await?;

    let cloned_vrchat_osc = vrchat_osc.clone();
    vrchat_osc.on_connect(move |res| match res {
        ServiceType::Osc(name, addr) => {
            log::info!("Connected to OSC server: {} at {}", name, addr);
        }
        ServiceType::OscQuery(name, addr) => {
            log::info!("Connected to OSCQuery Server: {} at {}", name, addr);
            let vrchat_osc = cloned_vrchat_osc.clone();
            tokio::spawn(async move {
                let params = vrchat_osc.get_parameter_from_addr("/avatar/parameters", addr).await.unwrap();
                log::info!("Received parameters: {:?}", params);
            });
        }
    }).await;

    let enabled = Arc::new(AtomicBool::new(false));
    let enabled_clone = enabled.clone();

    let root_node = OscRootNode::new().with_avatar();

    vrchat_osc.register("test", OscRootNode::new(), move |packet | { log::info!("Received an OSC message!!!:\n{:?}", packet)}).await?;

    vrchat_osc.register("clicker_enable", root_node, move |packet| {

        if let OscPacket::Message(msg) = packet {
            log::info!("Received OSC message: {:?}", msg);
            if let Some(rosc::OscType::Float(val)) = msg.args.get(0) {

                let new_enabled = (*val - 0.13).abs() < f32::EPSILON;
                let old_enabled = enabled_clone.swap(
                    new_enabled, Ordering::Relaxed);

                if old_enabled != new_enabled {
                    log::info!("Enabled bool set to {:?}", new_enabled);
                }
            }
        }
    }).await?;

    tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;

    log::info!("Waiting for Booba!");

    let (tx, rx) = oneshot::channel();

    tokio::spawn(async move {
        tokio::signal::ctrl_c().await.unwrap();
        let _ = tx.send(());
    });

    let clicker_vrchat_osc = vrchat_osc.clone();
    tokio::spawn(async move {
        clicker(&clicker_vrchat_osc, &click_mutex, rx).await.unwrap()
    }).await?;

    vrchat_osc.shutdown().await?;
    Ok(())
}
