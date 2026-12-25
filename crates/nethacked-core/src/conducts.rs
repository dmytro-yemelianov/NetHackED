use nethacked_types::ConductTracker;

pub fn record_kill(tracker: &mut ConductTracker) {
    tracker.killer += 1;
}

pub fn record_eat_meat(tracker: &mut ConductTracker) {
    tracker.unvegan += 1;
    tracker.unvegetarian += 1;
}

pub fn record_read(tracker: &mut ConductTracker) {
    tracker.literate += 1;
}

pub fn record_altar_action(tracker: &mut ConductTracker) {
    tracker.gnostic += 1;
}

pub fn record_wish(tracker: &mut ConductTracker) {
    tracker.wishes += 1;
}

pub fn record_polypile(tracker: &mut ConductTracker) {
    tracker.polypiles += 1;
}
