use std::{
    sync::Arc,
};

use vrchat_osc::{
    models::OscRootNode, Error, ServiceType, VRChatOSC
};
use rosc::{
    OscMessage,
    OscPacket
};
use tokio::{self, sync::Mutex};
use log;
use env_logger;

mod osc_inputs;
use osc_inputs::*;

async fn _osc_button(client: &VRChatOSC, button: OscButton, state: rosc::OscType) -> Result<(), Error> {
    client.send(
        OscPacket::Message(OscMessage {
            addr: button.to_string(),
            args: vec![state],
        }),
        "VRChat-Client-*"
    ).await?;

    Ok(())
}

async fn _osc_click(client: &VRChatOSC, _lock: &Mutex<()>) -> Result<(), Error> {
    _osc_button(&client, OscButton::Use(Side::Left), rosc::OscType::Int(1)).await?;
    tokio::time::sleep(tokio::time::Duration::from_millis(15)).await;
    _osc_button(&client, OscButton::Use(Side::Left), rosc::OscType::Int(0)).await?;
    tokio::time::sleep(tokio::time::Duration::from_millis(15)).await;

    Ok(())
}

async fn clicker(_client: &VRChatOSC, _lock: &Mutex<()>) -> Result<(), Error> {
    loop {
        log::info!("Test!");
        tokio::time::sleep(tokio::time::Duration::from_millis(1000)).await;
    };
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Error> {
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
                let params = vrchat_osc.get_parameter_from_addr(
                    "/avatar/parameters/", addr).await.unwrap();
                log::info!("Received paramters: {:?}", params);
            });
        }
    }).await;

    let root_node = OscRootNode::new().with_avatar();
    vrchat_osc.clone().register("clicker_service", root_node, |packet| {
        if let OscPacket::Message(msg) = packet {
            log::info!("Received OSC message: {:?}", msg);
        }
    }).await?;

    tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;

    log::info!("Waiting for Booba");

    tokio::spawn(async move {
        clicker(&vrchat_osc, &click_mutex).await
    }).await.unwrap()?;

    Ok(())
}
