//! Strategies generating conforming application messages.
//!
//! These exist for the wire compatibility oracle of `bliti-wire-compat`, which links the baseline
//! build of this crate alongside the current one and has each read what the other writes. The
//! generator lives here rather than in the oracle so that each build brings its own: the baseline
//! generates what it could say, the current build what it can say, and a message type added to
//! [`Message`] is exercised without anyone remembering to extend a list elsewhere.
//!
//! Conformance is the substance of it. The envelope faults on a member name that is mixed case,
//! that carries anything but letters, digits and hyphens, or that appears twice once lowercased. A
//! generator ignoring those rules produces messages both builds reject identically, which an oracle
//! reads as a compatibility failure rather than as the malformed input it is. So the naming rules
//! belong here, at every depth, inside `traits` and inside any generated value.
//!
//! The fields of [`Entry`] are public, so these build by struct literal and reach the whole
//! representable set rather than only what the constructors compose: `unit` is set by
//! [`Entry::quantity`] alone, but any entry may carry one, and the browser client or a third
//! implementation may send one that does. Some generated shapes therefore look semantically odd.
//! That is the intent: the wire admits them.

use std::collections::BTreeSet;

use jiff::civil::Date;
use proptest::prelude::*;
use serde_json::{Map, Value as Json};

use super::{
	config::{Failure, Outcome},
	messages::{Message, Secret, Span},
	readings::Entry,
};
use crate::provisioning::report::{
	Answer, DoneState, PromptKind, PromptReport, RunState, StepReport, StepState,
};

/// A well-formed member name: letters, digits and hyphens, wholly one case.
///
/// Both cases are generated. An upper case name is critical, and nesting one inside `traits` is a
/// shape a peer may legitimately send.
fn member_name() -> impl Strategy<Value = String> {
	prop::collection::vec(
		prop::sample::select(vec!['a', 'b', 'c', 'x', '9', '-']),
		1..8,
	)
	.prop_map(|cs| cs.into_iter().collect::<String>())
	.prop_flat_map(|name| {
		prop_oneof![
			Just(name.to_ascii_lowercase()),
			Just(name.to_ascii_uppercase())
		]
	})
}

/// An object whose member names conform and do not collide once lowercased.
///
/// The collision matters: `foo` and `FOO` are one member, and a message carrying both is malformed
/// rather than incompatible.
fn object_of(
	value: impl Strategy<Value = Json> + 'static,
) -> impl Strategy<Value = Map<String, Json>> {
	prop::collection::vec((member_name(), value), 0..4).prop_map(|entries| {
		let mut seen = BTreeSet::new();
		let mut object = Map::new();
		for (name, value) in entries {
			if seen.insert(name.to_ascii_lowercase()) {
				object.insert(name, value);
			}
		}
		object
	})
}

/// JSON whose every object member name conforms, at any depth.
fn json() -> impl Strategy<Value = Json> {
	let leaf = prop_oneof![
		Just(Json::Null),
		any::<bool>().prop_map(Json::Bool),
		any::<i32>().prop_map(|number| Json::Number(number.into())),
		// Finite and rounded as a reading's own values are, so that what is generated is what a
		// sender could have produced.
		(-1e6f64..1e6).prop_map(|number| {
			serde_json::Number::from_f64((number * 10_000.0).round() / 10_000.0)
				.map_or(Json::Null, Json::Number)
		}),
		"[a-z ]{0,12}".prop_map(Json::String),
	];
	leaf.prop_recursive(3, 12, 3, |inner| {
		prop_oneof![
			prop::collection::vec(inner.clone(), 0..3).prop_map(Json::Array),
			object_of(inner).prop_map(Json::Object),
		]
	})
}

/// A number of seconds, finite and rounded as a sender rounds one.
fn seconds() -> impl Strategy<Value = f64> {
	(0f64..1e6).prop_map(|seconds| (seconds * 10_000.0).round() / 10_000.0)
}

/// A time and its margin, as `curves` carries one (CRV).
fn span() -> impl Strategy<Value = Span> {
	(seconds(), seconds()).prop_map(|(duration, margin)| Span { duration, margin })
}

/// One fact or reading, over the whole representable set.
pub fn entry() -> impl Strategy<Value = Entry> {
	(
		any::<u64>(),
		"[a-z][a-z-]{0,14}",
		object_of(json()),
		// A kind outside the catalogue is included: the vocabulary is open, and a reader meeting one
		// renders the value stringified (NFO).
		prop::sample::select(vec![
			"text",
			"fraction",
			"quantity",
			"duration",
			"datetime",
			"ipv4",
			"ipv6",
			"novel-kind",
		]),
		prop::option::of("[a-z/]{1,12}"),
		prop::option::of(json()),
	)
		.prop_map(|(at, name, traits, kind, unit, value)| Entry {
			at,
			name,
			traits,
			kind: kind.to_owned(),
			unit,
			value,
		})
}

/// An outcome of the configuration a device holds.
fn outcome() -> impl Strategy<Value = Outcome> {
	prop::sample::select(vec![Outcome::Verifying, Outcome::Applied, Outcome::Failed])
}

/// A failure, with and without the stage a candidate's verification reached.
fn failure() -> impl Strategy<Value = Failure> {
	(
		"[a-z][a-z.0-9-]{0,16}",
		"[a-z ]{1,20}",
		prop::option::of("[a-z ]{1,16}"),
	)
		.prop_map(|(at, reason, reached)| Failure {
			at,
			reason,
			reached,
		})
}

/// One step of a `provision-state`, its optional members generated present and absent.
fn step_report() -> impl Strategy<Value = StepReport> {
	(
		"[a-z0-9-]{1,12}",
		"[A-Za-z ]{1,20}",
		prop::sample::select(vec![
			DoneState::Done,
			DoneState::NotDone,
			DoneState::Unknown,
		]),
		prop::option::of("[A-Za-z ]{1,20}"),
		prop::sample::select(StepState::ALL),
		prop::option::of((0u32..=100).prop_map(|n| f64::from(n) / 100.0)),
		prop::option::of("[a-z ]{1,20}"),
		prop::option::of(prop_oneof![object_of(json()), record_result()]),
	)
		.prop_map(
			|(id, title, done, why, state, progress, reason, result)| StepReport {
				id,
				title,
				done,
				why,
				state,
				progress,
				reason,
				result,
			},
		)
}

/// A step result carrying the board's record, its optional members present and absent.
fn record_result() -> impl Strategy<Value = Map<String, Json>> {
	(
		"[A-Z2-7]{4}",
		prop::option::of("[a-z0-9.]{1,6}"),
		prop::option::of("[a-f0-9-]{8,36}"),
		prop::option::of("[a-z0-9-]{8,40}"),
		(2000i16..2100, 1i8..=12, 1i8..=28, 0i8..24, 0i8..60, 0i8..60),
	)
		.prop_map(
			|(suffix, version, disk, passphrase, (y, mo, d, h, mi, s))| {
				let mut record = Map::new();
				record.insert("suffix".to_owned(), suffix.into());
				for (member, value) in [
					("version", version),
					("disk", disk),
					("passphrase", passphrase),
				] {
					if let Some(value) = value {
						record.insert(member.to_owned(), value.into());
					}
				}
				record.insert(
					"at".to_owned(),
					format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z").into(),
				);
				Map::from_iter([("record".to_owned(), Json::Object(record))])
			},
		)
}

/// A date an image may have been built on.
fn built() -> impl Strategy<Value = Date> {
	(2000i16..2100, 1i8..=12, 1i8..=28).prop_map(|(y, m, d)| Date::constant(y, m, d))
}

/// One open prompt of a `provision-state`, of a kind this build knows and of one it does not.
fn prompt_report() -> impl Strategy<Value = PromptReport> {
	(
		"[a-z0-9-]{1,10}",
		"[a-z0-9-]{1,12}",
		prop_oneof![
			Just(PromptKind::Notice),
			Just(PromptKind::Confirm),
			Just(PromptKind::Text),
			Just(PromptKind::Secret),
			"[a-z]{1,8}".prop_filter_map("a kind this build knows", |name| {
				match PromptKind::read(&name) {
					PromptKind::Other(name) => Some(PromptKind::Other(name)),
					_ => None,
				}
			}),
		],
		"[A-Za-z ]{1,30}",
		any::<bool>(),
		proptest::option::of("[a-z0-9-]{1,20}"),
	)
		.prop_map(|(id, step, kind, text, blocking, default)| PromptReport {
			id,
			step,
			kind,
			text,
			blocking,
			default,
		})
}

/// An answer: the boolean of a `confirm` prompt or the text of the others.
fn answer() -> impl Strategy<Value = Answer> {
	prop_oneof![
		any::<bool>().prop_map(Answer::boolean),
		"[A-Za-z0-9 ]{0,20}".prop_map(Answer::text),
	]
}

/// One application message, over every type this build knows.
///
/// A type added to [`Message`] belongs here too. The oracle's reach is exactly this strategy's
/// reach, and a type left out is a type never checked.
///
/// Facts and readings are weighted to about half of what is generated, as they were when they were
/// half the types: they carry the most shapes, and every type added would otherwise thin them.
pub fn message() -> impl Strategy<Value = Message> {
	prop_oneof![
		1 => ("[a-z-]{1,10}", "[0-9.]{1,8}")
			.prop_map(|(name, version)| Message::Hello { name, version }),
		1 => "[a-z-]{1,10}".prop_map(|topic| Message::Subscribe { topic }),
		7 => entry().prop_map(Message::Fact),
		7 => entry().prop_map(Message::Reading),
		1 => Just(Message::EndOfBatch),
		// The configuration session of CFG. The document, capabilities and act-answer payloads ride as
		// raw JSON, so they are generated over the same conforming-JSON strategy as everything else.
		1 => Just(Message::Configure),
		1 => (object_of(json()), prop::option::of(object_of(json()))).prop_map(
			|(document, capabilities)| Message::Configuration {
				document,
				capabilities,
			}
		),
		1 => (
			any::<bool>(),
			outcome(),
			prop::option::of(failure()),
			prop::collection::vec(json(), 0..3),
			prop::option::of(object_of(json()))
		)
			.prop_map(
				|(busy, outcome, failure, attachments, capabilities)| Message::State {
					busy,
					outcome,
					failure,
					attachments,
					capabilities
				}
			),
		1 => ("[a-z-]{1,10}", "[a-z][a-z.0-9-]{0,16}", "[a-z ]{1,20}")
			.prop_map(|(act, at, reason)| Message::CannotAct { act, at, reason }),
		1 => ("[a-z][a-z.0-9-]{0,16}", "[a-z ]{1,20}")
			.prop_map(|(at, reason)| Message::CannotConfigure { at, reason }),
		1 => prop::option::of("[a-z0-9]{1,15}").prop_map(|interface| Message::Scan { interface }),
		1 => prop::option::of("[a-z0-9]{1,15}").prop_map(|interface| Message::Survey { interface }),
		1 => prop::collection::vec(json(), 0..3)
			.prop_map(|access_points| Message::Networks { access_points }),
		1 => object_of(json()).prop_map(|spectrum| Message::Spectrum { spectrum }),
		// The power stream of CTL. Acts and causes are open strings on the wire, so any are generated.
		1 => Just(Message::Power),
		1 => prop::collection::vec("[a-z-]{1,10}", 0..4).prop_map(|acts| Message::Acts { acts }),
		1 => "[a-z-]{1,10}".prop_map(|act| Message::Act { act }),
		1 => Just(Message::Accepted),
		1 => ("[a-z-]{1,10}", "[a-z-]{1,14}")
			.prop_map(|(act, cause)| Message::GoingAway { act, cause }),
		// The curve stream of CRV. The document rides raw, so any conforming JSON is generated for it:
		// whether it is a curve document is the device's to judge, not the envelope's.
		1 => Just(Message::Curve),
		1 => (
			prop::option::of(object_of(json()).prop_map(Json::Object)),
			prop::option::of(span()),
			prop::option::of(span()),
		)
			.prop_map(|(document, lasts, recharge)| Message::Curves {
				document,
				lasts,
				recharge,
			}),
		1 => object_of(json()).prop_map(|document| Message::Load {
			document: Json::Object(document)
		}),
		1 => Just(Message::Reset),
		// The Tailscale stream of TSC. The optional members of an act are generated present and absent.
		1 => Just(Message::Tailscale),
		1 => prop::collection::vec("[a-z-]{1,10}", 0..4)
			.prop_map(|acts| Message::TailscaleActs { acts }),
		1 => (
			"[a-z-]{1,10}",
			prop::option::of("[a-z-]{1,10}"),
			prop::option::of("[a-zA-Z0-9-]{1,30}".prop_map(Secret::new)),
			prop::option::of("[a-z0-9-]{1,15}"),
			prop::option::of("[a-z0-9.-]{1,15}"),
		)
			.prop_map(|(act, method, key, name, peer)| Message::TailscaleAct {
				act,
				method,
				key,
				name,
				peer,
			}),
		1 => Just(Message::TailscaleAccepted),
		1 => "https://[a-z]{1,10}\\.example/[a-z0-9]{1,12}"
			.prop_map(|url| Message::TailscaleLoginLink { url: Secret::new(url) }),
		1 => object_of(json()).prop_map(|result| Message::TailscaleResult { result }),
		1 => "[a-z ]{1,20}".prop_map(|reason| Message::TailscaleFailed { reason }),
		// The Tamanu stream of TMU.
		1 => Just(Message::Tamanu),
		1 => prop::collection::vec("[a-z-]{1,10}", 0..4)
			.prop_map(|acts| Message::TamanuActs { acts }),
		1 => "[a-z-]{1,10}".prop_map(|act| Message::TamanuAct { act }),
		1 => Just(Message::TamanuAccepted),
		1 => "[a-z ]{1,20}".prop_map(|reason| Message::TamanuFailed { reason }),
		// The Bluetooth stream of BTC.
		1 => Just(Message::Bluetooth),
		1 => prop::collection::vec("[a-z-]{1,10}", 0..3)
			.prop_map(|acts| Message::BluetoothActs { acts }),
		1 => "[a-z-]{1,10}".prop_map(|act| Message::BluetoothAct { act }),
		1 => Just(Message::BluetoothAccepted),
		// The provisioning stream of PRS.
		1 => Just(Message::Provision),
		1 => (
			1u32..4,
			built(),
			prop::sample::select(RunState::ALL),
			any::<(bool, bool)>(),
			prop::collection::vec(step_report(), 0..4),
			prop::collection::vec(prompt_report(), 0..3),
		)
			.prop_map(|(revision, built, run, (checked, provisioned), steps, prompts)| Message::ProvisionState {
				revision,
				built,
				run,
				checked,
				provisioned,
				steps,
				prompts,
			}),
		1 => (
			"[a-z-]{1,10}",
			prop::option::of(prop::collection::vec("[a-z0-9-]{1,10}", 0..4)),
			prop::option::of("[a-z0-9-]{1,10}"),
			prop::option::of(answer()),
		)
			.prop_map(|(act, steps, prompt, value)| Message::ProvisionAct {
				act,
				steps,
				prompt,
				value,
			}),
		1 => Just(Message::ProvisionAccepted),
	]
}

#[cfg(test)]
mod tests {
	use proptest::{strategy::ValueTree, test_runner::TestRunner};

	use super::{
		super::envelope::{MessageSet, Reading, read},
		*,
	};

	fn sample(count: usize) -> Vec<Message> {
		let mut runner = TestRunner::deterministic();
		let strategy = message();
		(0..count)
			.map(|_| strategy.new_tree(&mut runner).unwrap().current())
			.collect()
	}

	/// Every generated message is one this build reads without fault, skip or refusal. A generator
	/// producing anything else would have the oracle report a compatibility failure for a message no
	/// peer would have sent.
	///
	/// Read rather than round-tripped: the envelope lowercases member names, so a message carrying a
	/// critical trait does not return byte for byte. Whether the other build preserved what this one
	/// sent is the oracle's question, and it folds case to ask it.
	#[test]
	fn everything_generated_is_conforming() {
		for message in sample(2000) {
			let reading = read::<Message>(&message.to_json());
			assert!(
				matches!(reading, Ok(Reading::Message(_))),
				"{message:?} read as {reading:?}"
			);
		}
	}

	/// The oracle is worth its coverage of the optional members, which is where a removal hides: a
	/// member absent from every generated message is one whose loss nothing would notice.
	#[test]
	fn the_optional_members_are_reached() {
		let (mut unit, mut no_value, mut traits, mut critical_trait) = (0, 0, 0, 0);
		for message in sample(2000) {
			let (Message::Fact(entry) | Message::Reading(entry)) = &message else {
				continue;
			};
			if entry.unit.is_some() {
				unit += 1;
			}
			if entry.value.is_none() {
				no_value += 1;
			}
			if !entry.traits.is_empty() {
				traits += 1;
			}
			if entry
				.traits
				.keys()
				.any(|name| name.chars().any(|c| c.is_ascii_uppercase()))
			{
				critical_trait += 1;
			}
		}
		assert!(unit > 100, "entries carrying a unit: {unit}");
		assert!(no_value > 100, "entries without a value: {no_value}");
		assert!(traits > 100, "entries carrying traits: {traits}");
		assert!(
			critical_trait > 100,
			"entries carrying a critical trait: {critical_trait}"
		);
	}

	/// The configuration session's optional members are reached too, each both present and absent.
	#[test]
	fn the_configuration_optional_members_are_reached() {
		let (mut capabilities, mut failed, mut reached, mut addressed, mut unaddressed) =
			(0, 0, 0, 0, 0);
		// A failure carrying a stage is rare among every message, so the sample is large.
		for message in sample(8000) {
			match &message {
				Message::Configuration {
					capabilities: Some(_),
					..
				}
				| Message::State {
					capabilities: Some(_),
					..
				} => capabilities += 1,
				Message::State {
					failure: Some(failure),
					..
				} => {
					failed += 1;
					reached += usize::from(failure.reached.is_some());
				}
				Message::Scan { interface } | Message::Survey { interface } => {
					if interface.is_some() {
						addressed += 1;
					} else {
						unaddressed += 1;
					}
				}
				_ => {}
			}
		}
		assert!(
			capabilities > 20,
			"configurations carrying capabilities: {capabilities}"
		);
		assert!(failed > 10, "states carrying a failure: {failed}");
		assert!(reached > 5, "failures carrying a stage: {reached}");
		assert!(addressed > 20, "acts naming an interface: {addressed}");
		assert!(unaddressed > 20, "acts naming none: {unaddressed}");
	}

	/// The optional members of `curves` are reached too, each both present and absent.
	#[test]
	fn the_curve_optional_members_are_reached() {
		let (mut document, mut lasts, mut recharge, mut bare) = (0, 0, 0, 0);
		for message in sample(4000) {
			let Message::Curves {
				document: d,
				lasts: l,
				recharge: r,
			} = &message
			else {
				continue;
			};
			document += usize::from(d.is_some());
			lasts += usize::from(l.is_some());
			recharge += usize::from(r.is_some());
			bare += usize::from(d.is_none() && l.is_none() && r.is_none());
		}
		assert!(document > 20, "curves carrying a document: {document}");
		assert!(lasts > 20, "curves carrying lasts: {lasts}");
		assert!(recharge > 20, "curves carrying recharge: {recharge}");
		assert!(bare > 5, "curves carrying nothing: {bare}");
	}

	/// Every type this build knows is generated. A type in the set but not in the strategy is a type
	/// the oracle never exercises.
	#[test]
	fn every_known_type_is_generated() {
		let generated: BTreeSet<String> = sample(2000)
			.iter()
			.map(|message| {
				let json: Json = serde_json::from_slice(&message.to_json()).unwrap();
				json.get("type").unwrap().as_str().unwrap().to_owned()
			})
			.collect();
		for known in Message::known_types() {
			assert!(generated.contains(*known), "{known} is never generated");
		}
	}
}
