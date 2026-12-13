//! Checking a password through PAM, under the service `bliti` (`services/bliti.pam`), so the
//! operating system's own policies, its failure delays and lockouts included, govern it (CPW).

use pam_client::{Context, ErrorCode, Flag, conv_mock::Conversation};

use super::Verdict;

const SERVICE: &str = "bliti";

pub fn check(account: &str, password: &str) -> Verdict {
	let conversation = Conversation::with_credentials(account, password);
	let mut context = match Context::new(SERVICE, Some(account), conversation) {
		Ok(context) => context,
		Err(err) => return Verdict::Failed(format!("starting PAM: {err}")),
	};
	match context
		.authenticate(Flag::NONE)
		.and_then(|()| context.acct_mgmt(Flag::NONE))
	{
		Ok(()) => Verdict::Accepted,
		Err(err) => match err.code() {
			ErrorCode::AUTH_ERR => Verdict::Rejected("the password is wrong".to_owned()),
			// The operating system refusing the account or the attempt, under its own policy.
			ErrorCode::MAXTRIES
			| ErrorCode::PERM_DENIED
			| ErrorCode::ACCT_EXPIRED
			| ErrorCode::NEW_AUTHTOK_REQD
			| ErrorCode::AUTHTOK_EXPIRED
			| ErrorCode::CRED_INSUFFICIENT
			| ErrorCode::CRED_EXPIRED => Verdict::Rejected(err.to_string()),
			_ => Verdict::Failed(err.to_string()),
		},
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	// Against this machine's own PAM, as the user running the tests: pam_unix checks the caller's
	// own password without root. Ignored, as a stack with faillock counts the attempt.
	#[test]
	#[ignore = "talks to this machine's PAM"]
	fn a_wrong_password_is_rejected_by_the_system() {
		let account = std::env::var("USER").expect("USER names the account running the tests");
		assert_eq!(
			check(&account, "certainly-not-the-password"),
			Verdict::Rejected("the password is wrong".to_owned()),
		);
	}
}
