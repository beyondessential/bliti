//! The message set's table of types and their critical members (MSG).

use super::Message;
use crate::channel::envelope::{Criticality, MessageSet};

impl MessageSet for Message {
	fn known_types() -> &'static [&'static str] {
		&[
			"hello",
			"subscribe",
			"fact",
			"reading",
			"end-of-batch",
			"configure",
			"configuration",
			"state",
			"cannot-act",
			"cannot-configure",
			"scan",
			"survey",
			"networks",
			"spectrum",
			"power",
			"acts",
			"act",
			"accepted",
			"going-away",
			"curve",
			"curves",
			"load",
			"reset",
			"tailscale",
			"tailscale-acts",
			"tailscale-act",
			"tailscale-accepted",
			"tailscale-login-link",
			"tailscale-result",
			"tailscale-failed",
			"tamanu",
			"tamanu-acts",
			"tamanu-act",
			"tamanu-accepted",
			"tamanu-failed",
			"bluetooth",
			"bluetooth-acts",
			"bluetooth-act",
			"bluetooth-accepted",
			"provision",
			"provision-state",
			"provision-act",
			"provision-accepted",
		]
	}

	/// `hello` carries no critical member; `subscribe` carries exactly one, its selector. The feature
	/// types NFO and CFG own are unconstrained: they name their own critical members through
	/// [`MessageSet::critical_members`] rather than being pinned here.
	fn criticality(type_name: &str) -> Criticality {
		match type_name {
			"hello" => Criticality::Exactly(&[]),
			"subscribe" => Criticality::Exactly(&["topic"]),
			_ => Criticality::Unconstrained,
		}
	}

	fn critical_members(type_name: &str) -> &'static [&'static str] {
		match type_name {
			"subscribe" => &["topic"],
			// `configuration` pins its document critical, so a peer that cannot read the document does not
			// act on the message carrying it (CFG).
			"configuration" => &["document"],
			// `act` pins its selector critical, so a device does not carry out an act it has not read
			// (CTL).
			"act" => &["act"],
			// `tailscale-act` pins every member critical, since an act carried out without a parameter it
			// did not read would be a different act (TSC).
			"tailscale-act" => &["act", "method", "key", "name", "peer"],
			// `tamanu-act` pins its act critical for the same reason (TMU).
			"tamanu-act" => &["act"],
			// `bluetooth-act` pins its selector critical, since each act changes whether the device can
			// be reached at all (BTC).
			"bluetooth-act" => &["act"],
			// `provision-act` pins every member critical, since an act carried out without a
			// parameter it did not read would be a different act (PRS).
			"provision-act" => &["act", "steps", "prompt", "value"],
			_ => &[],
		}
	}
}
