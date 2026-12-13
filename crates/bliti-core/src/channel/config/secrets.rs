//! The secrets a configuration holds, which a device withholds from a channel that is not unlocked
//! (NET, CPW).
//!
//! Worked on the raw document rather than a [`super::Document`], so a member a newer peer added
//! survives withholding as it survives the rest of the round trip.

use serde_json::{Map, Value as Json};

use super::{
	Invalid,
	Segment::{Index, Name},
	path,
};

/// The secret members of a wireless candidate's `security`, by its `kind` (WLAN). The hotspot's
/// passphrase is not one: it is meant to be handed out (HOT).
fn secret_members(kind: Option<&str>) -> &'static [&'static str] {
	match kind {
		Some("psk" | "sae" | "psk-sae") => &["passphrase"],
		Some("enterprise") => &["password", "client-key", "client-key-passphrase"],
		_ => &[],
	}
}

/// Each secret member a document carries: the candidate's position, and the member's name.
fn each_secret(document: &mut Map<String, Json>, mut visit: impl FnMut(usize, &str, &mut Json)) {
	let Some(Json::Array(attachments)) = document.get_mut("attachments") else {
		return;
	};
	for (index, candidate) in attachments.iter_mut().enumerate() {
		let Some(Json::Object(security)) = candidate.get_mut("security") else {
			continue;
		};
		let members = secret_members(security.get("kind").and_then(Json::as_str));
		for member in members {
			if let Some(value) = security.get_mut(*member) {
				visit(index, member, value);
			}
		}
	}
}

/// The document with every secret it holds carried as `null`.
pub fn withhold(document: &Map<String, Json>) -> Map<String, Json> {
	let mut withheld = document.clone();
	each_secret(&mut withheld, |_, _, value| *value = Json::Null);
	withheld
}

/// Refuse a document carrying `null` for a secret, at that member: a secret withheld from the client
/// and written back as it was read (NET).
pub fn check_none_withheld(document: &Map<String, Json>) -> Result<(), Invalid> {
	let mut found = None;
	let mut document = document.clone();
	each_secret(&mut document, |index, member, value| {
		if found.is_none() && value.is_null() {
			found = Some(path(&[
				Name("attachments"),
				Index(index),
				Name("security"),
				Name(member),
			]));
		}
	});
	match found {
		Some(at) => Err(Invalid::at(
			at,
			"a withheld secret cannot be proposed; unlock the device and send it",
		)),
		None => Ok(()),
	}
}

#[cfg(test)]
mod tests {
	use serde_json::json;

	use super::*;

	fn document(value: Json) -> Map<String, Json> {
		match value {
			Json::Object(map) => map,
			_ => unreachable!(),
		}
	}

	fn sample() -> Map<String, Json> {
		document(json!({
			"attachments": [
				{"kind": "wired-dhcp", "interface": "eth0"},
				{"kind": "wireless", "ssid": "clinic", "security": {"kind": "psk", "passphrase": "secret1"}},
				{"kind": "wireless", "ssid": "staff", "security": {
					"kind": "enterprise", "eap": "peap", "identity": "nurse", "password": "secret2",
					"future": "kept"
				}},
				{"kind": "wireless", "ssid": "lab", "security": {
					"kind": "enterprise", "eap": "tls", "identity": "lab", "client-cert": "cert",
					"client-key": "key", "client-key-passphrase": "secret3"
				}},
			],
			"hotspot": {"enabled": true, "ssid": "bliti", "passphrase": "handed-out"},
		}))
	}

	/// Every wireless secret is carried as null, and nothing else changes (NET, WLAN).
	#[test]
	fn withholding_nulls_the_wireless_secrets_alone() {
		let withheld = withhold(&sample());
		assert_eq!(
			Json::Object(withheld),
			json!({
				"attachments": [
					{"kind": "wired-dhcp", "interface": "eth0"},
					{"kind": "wireless", "ssid": "clinic", "security": {"kind": "psk", "passphrase": null}},
					{"kind": "wireless", "ssid": "staff", "security": {
						"kind": "enterprise", "eap": "peap", "identity": "nurse", "password": null,
						"future": "kept"
					}},
					{"kind": "wireless", "ssid": "lab", "security": {
						"kind": "enterprise", "eap": "tls", "identity": "lab", "client-cert": "cert",
						"client-key": null, "client-key-passphrase": null
					}},
				],
				"hotspot": {"enabled": true, "ssid": "bliti", "passphrase": "handed-out"},
			})
		);
	}

	/// A document with its secrets in full is proposable; one carrying a withheld secret is refused at
	/// that member (NET).
	#[test]
	fn a_withheld_secret_is_refused_at_its_member() {
		assert_eq!(check_none_withheld(&sample()), Ok(()));
		let refused = check_none_withheld(&withhold(&sample())).unwrap_err();
		assert_eq!(refused.at, "$['attachments'][1]['security']['passphrase']");

		let mut enterprise = sample();
		enterprise["attachments"][3]["security"]["client-key"] = Json::Null;
		let refused = check_none_withheld(&enterprise).unwrap_err();
		assert_eq!(refused.at, "$['attachments'][3]['security']['client-key']");
	}
}
