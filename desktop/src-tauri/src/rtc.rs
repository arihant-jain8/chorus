use axum::body::Bytes;
use std::{error::Error, net::SocketAddr, time::Instant};
use str0m::{
    Candidate, Event, IceConnectionState, Input, Output, Rtc, RtcConfig,
    change::SdpOffer,
    format::Codec,
    media::{Frequency, MediaTime, Mid},
    net::{Protocol, Receive},
};
use tokio::{net::UdpSocket, sync::broadcast};

pub struct Session {
    pub rtc: Rtc,
    pub socket: UdpSocket,
    pub addr: SocketAddr,
}

pub async fn answer_offer(sdp: &str) -> Result<(Session, String), Box<dyn Error + Send + Sync>> {
    let sdp_offer = SdpOffer::from_sdp_string(sdp)?;

    let local_ip = local_ip_address::local_ip()?;
    let socket = UdpSocket::bind((local_ip, 0)).await?;
    let addr = socket.local_addr()?;

    let mut rtc = RtcConfig::new().build(Instant::now());
    rtc.add_local_candidate(Candidate::host(addr, "udp")?);

    let answer = rtc.sdp_api().accept_offer(sdp_offer)?;

    Ok((Session { rtc, socket, addr }, answer.to_sdp_string()))
}

pub async fn run(
    session: Session,
    mut opus_rx: broadcast::Receiver<Bytes>,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let Session {
        mut rtc,
        socket,
        addr,
    } = session;

    let mut mid: Option<Mid> = None; // which line of the call carries the audio
    let mut rtp_time: u64 = 0; // counter

    loop {
        // Part A: Do everything the brain (st0rm) asks
        let wake_at = loop {
            match rtc.poll_output()? {
                // waiting for message from st0rm
                Output::Timeout(t) => {
                    break t;
                }
                Output::Transmit(t) => {
                    // send it to phone
                    let _ = socket.send_to(&t.contents, t.destination).await;
                }
                Output::Event(event) => match event {
                    Event::Connected => println!("Phone connected over WebRTC"),
                    Event::MediaAdded(m) => mid = Some(m.mid),
                    Event::IceConnectionStateChange(IceConnectionState::Disconnected) => {
                        println!("Phone disconnected");
                        return Ok(());
                    }
                    _ => {}
                },
            }
        };

        // Part B: wait for something to happen, then tell the brain
        let mut buf = vec![0u8; 2000]; // packets are uner 1500

        tokio::select! {
            // 1. a packet arrives (from phone)
            res = socket.recv_from(&mut buf) => {
                let Ok((n, source)) = res else { continue };
                let Ok(contents) = buf[..n].try_into() else { continue };

                let input = Input::Receive(Instant::now(), Receive {
                    proto: Protocol::Udp,
                    source,                 // who sent it
                    destination: addr,      // us
                    contents,
                });

                // give the packet to st0rm
                if rtc.accepts(&input) {
                    rtc.handle_input(input)?;
                }
            }


            // 2. sleep until wake at -> tell the brain the time
            _ = tokio::time::sleep_until(wake_at.into()) => {
                rtc.handle_input(Input::Timeout(Instant::now()))?
            }

            // 3. a new 20 ms audio packet is ready
            res = opus_rx.recv() => {
                match res {
                    Ok(packet) => {
                        if let Some(mid) = mid && let Some(writer) = rtc.writer(mid) {
                            // which number did both sides agree on for Opus?
                            let pt = writer
                                .payload_params()
                                .find(|p| p.spec().codec == Codec::Opus)
                                .map(|p| p.pt());

                            if let Some(pt) = pt {
                                let time = MediaTime::new(rtp_time, Frequency::FORTY_EIGHT_KHZ);
                                writer.write(pt, Instant::now(), time, &packet[..])?;
                            }

                            rtp_time += 960;
                        }
                    },
                    Err(broadcast::error::RecvError::Lagged(n)) => rtp_time += n * 960,
                    Err(broadcast::error::RecvError::Closed) => return Ok(()),
                }
            }
        }
    }
}
