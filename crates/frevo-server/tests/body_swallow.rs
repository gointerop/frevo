//! server.params.010: the answer to a form body over `max-http-form-post-size` is delivered,
//! never replaced by a connection reset. The request is record `server.params.005-f`, sent to
//! 30 freshly started `frevo` processes (the reset shows on a process's first requests); each
//! answer is graded against HAPI's recorded one.

mod common;

use common::{Frevo, Launch, free_port, grade_one, probe_case};

// covers: server.params.010
#[test]
fn an_over_limit_form_body_gets_its_answer_every_time() {
    let id = "server.params.005-f";
    for attempt in 1..=30 {
        let f = Frevo::listening(&Launch {
            port: Some(free_port()),
            ..Default::default()
        });
        assert_eq!(
            grade_one(&f, id, probe_case(id)),
            None,
            "attempt {attempt}: {id} differs from HAPI's answer"
        );
    }
}
