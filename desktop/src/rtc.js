// Low delay mode: Opus over WebRTC. The browser decodes it and handles the timing.
export async function openCall(onStream, onLost) {
  const pc = new RTCPeerConnection();
  pc.ontrack = (e) => onStream(new MediaStream([e.track]));
  pc.onconnectionstatechange = () => {
    if (pc.connectionState === "failed") onLost();
  };

  pc.addTransceiver("audio", { direction: "recvonly" }); // "I only want to listen"
  const offer = await pc.createOffer();
  // browsers decode Opus as mono unless we ask for stereo
  offer.sdp = offer.sdp.replace("useinbandfec=1", "useinbandfec=1;stereo=1");
  await pc.setLocalDescription(offer);

  // a short /ws visit, only to swap the offer and the answer
  const ws = new WebSocket(`ws://${location.host}/ws`);
  ws.onopen = () => ws.send(JSON.stringify({ cmd: "rtc_offer", sdp: offer.sdp }));
  ws.onerror = onLost;
  ws.onmessage = async (e) => {
    const msg = JSON.parse(e.data);
    if (msg.event !== "rtc-answer") return;
    ws.close();
    if (pc.signalingState === "closed") return; // stopped while we were waiting
    await pc.setRemoteDescription({ type: "answer", sdp: msg.payload });
  };
  return pc;
}
