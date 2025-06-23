use std::sync::Arc;

use vrchat_osc::{
    models::OscRootNode, Error, ServiceType, VRChatOSC
};
use rosc::{
    OscMessage,
    OscPacket
};
use tokio;
use log;
use env_logger;


async fn osc_click(client: Arc<VRChatOSC>) -> Result<(), Error> {
    client.send(
        OscPacket::Message(OscMessage {
            addr: "/input/UseLeft".to_owned(), 
            args: vec![rosc::OscType::Int(1)],
        }),
        "VRChat-Client-*"
    ).await?;

    tokio::time::sleep(tokio::time::Duration::from_millis(15)).await;

    Ok(())
}


#[tokio::main]
async fn main() -> Result<(), Error> {
    env_logger::builder()
        .filter_level(log::LevelFilter::Debug)
        .init();

    let vrchat_osc = VRChatOSC::new().await?;

    let cloned_vrchat_osc = vrchat_osc.clone();
    vrchat_osc.on_connect(move |res| match res {
        ServiceType::Osc(name, addr) => {
            log::info!("Connected to OSC server: {} at {}", name, addr);
            let vrchat_osc = cloned_vrchat_osc.clone();
            tokio::spawn(async move {
                vrchat_osc.send_to_addr(
                    OscPacket::Message(
                        OscMessage {
                            addr: "/avatar/parameters/Booba".to_string(), 
                            args: vec![rosc::OscType::String("Connected".to_string())],
                        }), 
                    addr,
                ).await.unwrap();
                log::info!("Sent message to OSC server.");
            });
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
    vrchat_osc.register("clicker_service", root_node, |packet| {
        if let OscPacket::Message(msg) = packet {
            log::info!("Received OSC message: {:?}", msg);
        }
    }).await?;

    tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;

    

    Ok(())
}
