use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const KORT: Duration = Duration::from_millis(250);

fn noot(note: u8, velocity: u8) -> MidiMessage {
    MidiMessage::NoteOn { channel: 3, note, velocity }
}

/// Zet `berichten` in het kanaal zodra het wachten loopt en geeft trigger + doorgestuurde berichten.
fn leer(via_usb: bool, vooraf: Vec<MidiMessage>, berichten: Vec<MidiMessage>) -> (Option<MidiPresetTrigger>, usize) {
    let (usb_tx, usb_rx) = bounded(64);
    let (ble_tx, ble_rx) = bounded(64);
    let tx = if via_usb { usb_tx.clone() } else { ble_tx.clone() };
    for m in vooraf { tx.send(m).unwrap(); }
    let zender = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(60));
        for m in berichten { tx.send(m).unwrap(); }
    });
    let door = std::cell::Cell::new(0);
    let trigger = AppState::wacht_op_knop(Some(&usb_rx), &ble_rx, KORT, &|_| door.set(door.get() + 1), &AtomicBool::new(false));
    zender.join().unwrap();
    (trigger, door.get())
}

#[test]
fn knop_inleren_hoort_usb_en_bluetooth() {
    let verwacht = Some(MidiPresetTrigger::Note { channel: Some(3), note: 40 });
    assert_eq!(leer(true, vec![], vec![noot(40, 90)]).0, verwacht);
    assert_eq!(leer(false, vec![], vec![noot(40, 90)]).0, verwacht);
}

#[test]
fn knop_inleren_slaat_pedaal_releases_en_oude_berichten_over() {
    let cc = |value| MidiMessage::ControlChange { channel: 0, controller: 11, value };
    let (trigger, door) = leer(false, vec![noot(10, 90), noot(11, 0)], vec![cc(63), noot(12, 0), cc(127)]);
    assert_eq!(trigger, Some(MidiPresetTrigger::ControlChange { channel: Some(0), controller: 11, value: 127 }));
    assert_eq!(door, 2, "beide releases gaan door naar de audio");
}

#[test]
fn knop_inleren_eindigt_bij_annuleren_en_time_out() {
    let (_tx, ble_rx) = bounded(1);
    let begin = Instant::now();
    let stop = AtomicBool::new(true);
    assert_eq!(AppState::wacht_op_knop(None, &ble_rx, Duration::from_secs(20), &|_| {}, &stop), None);
    assert!(begin.elapsed() < Duration::from_secs(2), "annuleren wacht de volle tijd niet uit");
    stop.store(false, Ordering::Relaxed);
    assert_eq!(AppState::wacht_op_knop(None, &ble_rx, KORT, &|_| {}, &stop), None);
}

/// Tot en met 1.1.11 wachtte de MIDI-thread hier voorgoed op zijn eigen slot: daarna was elk klavier stom.
#[test]
fn regelaar_inleren_zet_de_midi_verwerking_niet_vast() {
    use std::sync::Arc;
    use parking_lot::RwLock;
    *misc_cc_learning().write() = Some(MiscCcTarget::BackgroundGain);
    let (klaar, wacht) = crossbeam_channel::bounded(1);
    std::thread::spawn(move || {
        for value in [10, 60] {
            AppState::handle_midi_message(
                MidiMessage::ControlChange { channel: 3, controller: 20, value },
                &Arc::new(RwLock::new(None)), &Arc::new(RwLock::new(None)), &Arc::new(RwLock::new(None)),
                &Arc::new(RwLock::new(Vec::new())), &Arc::new(RwLock::new(Vec::new())), &Arc::new(RwLock::new(Vec::new())),
                &Arc::new(RwLock::new(Vec::new())), &Arc::new(RwLock::new(Vec::new())), &Arc::new(RwLock::new(Vec::new())),
                false,
            );
        }
        let _ = klaar.send(());
    });
    wacht.recv_timeout(std::time::Duration::from_secs(5)).expect("MIDI-verwerking staat vast");
    assert!(misc_cc_learning().read().is_none());
    let gekoppeld = misc_cc_bindings().read().iter().any(|b| b.target == MiscCcTarget::BackgroundGain && b.channel == 3 && b.cc == 20);
    assert!(gekoppeld);
    misc_cc_bindings().write().retain(|b| b.target != MiscCcTarget::BackgroundGain);
    misc_cc_pending().write().clear();
}
