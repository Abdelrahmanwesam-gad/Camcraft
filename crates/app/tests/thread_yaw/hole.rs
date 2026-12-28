//! #8954: a WCS turned about Z must not make a drilled hole read as closed.

use camcraft_app::operation::OpStatus;

use super::{
    DRILL_FLOOR, R_M8, assert_clean, drill_ahead, multi_world, status, tap_drill_for, try_thread, turn_wcs,
};

#[test]
fn a_turned_wcs_threads_a_drilled_hole_and_refuses_an_undrilled_one() {
    for deg in [30.0, 90.0] {
        let (world, mut history) = multi_world();
        turn_wcs(&world, &mut history, deg);
        drill_ahead(&world, &mut history, tap_drill_for(R_M8), DRILL_FLOOR);
        let msg = try_thread(&world, &mut history);
        assert_eq!(msg, "", "a {deg} degree WCS still threads the drilled hole: {msg}");
        assert_eq!(status(&world, "Thread1"), OpStatus::Ok);
        assert_clean(&world);

        let (world, mut history) = multi_world();
        turn_wcs(&world, &mut history, deg);
        let msg = try_thread(&world, &mut history);
        assert!(msg.contains("the hole at (0.000, 0.000) is not drilled yet"), "{deg}: {msg}");
        assert_eq!(status(&world, "Thread1"), OpStatus::Never);
    }
}
