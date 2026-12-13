---
id: CPW
---

# Control password

A device asks for the password of one of its operating-system accounts before it changes itself at a client's request or hands over its network's secrets, in addition to the presence token every channel already needs.

## The control account

A device MUST take as its control password the password of one operating-system account, the control account.

The control account MUST be the account named by the `--control-account` option of the device software's `daemon` command, and where that option is not given, the regular account with the lowest user ID.

A regular account is one whose user ID lies in the range the operating system allots to accounts people log in with.

A device MUST check a password by the operating system's own authentication of the control account, so that the operating system's policies govern it, including any it applies to repeated failures.

> [!NOTE]
> The first regular account is the one an image creates for whoever administers it, so the password an administrator already logs in and elevates with is the one that unlocks control, and nothing new has to be set or remembered.

## Protected, open and failed

Control is open where the control account does not exist, has no password set, has an empty password, or is locked or disabled, an account whose expiry date has passed included.

Control is protected where the control account exists with a password that is set, not empty, and neither locked nor disabled.

Where a device cannot tell which holds, or the operating system's authentication fails for a reason other than the password given, control has failed, and a device MUST treat no channel as unlocked while it stays failed.

A device MUST decide whether control is protected, open or failed each time it answers `unlock` or a request that waits on an unlocked channel, rather than once for the life of a channel.

Where control is open, a device MUST treat every channel as unlocked.

A device MUST report the decision as the fact `control-protection` of [NFO](../device-info.md): `password` where control is protected, `open` where it is open, and `broken`, carrying the reason, where it has failed.

A device MUST send `control-protection` again whenever its decision differs from the one it last sent on that feed.

> [!NOTE]
> A device imaged without a password, or configured with an account it does not have, has open control, and so does one whose control account an administrator disables. Changing the password is how access to control is withdrawn; disabling the account removes the gate.
> Failing closed keeps a fault in the device's authentication from opening control without anyone noticing, and reporting it says why every password is being refused.

## Unlocking a channel

The unlock stream is a stream role beyond those of [MSG](../messages.md), established as [MSG](../messages.md) requires by which end opened the stream and by its first message.

A client MUST unlock a channel by opening a stream whose first message is `unlock`, carrying `password`.

A device MUST answer every `unlock` exactly once: with `unlocked` where control is protected and the operating system's authentication of the control account accepts the password, or where control is open, and otherwise with `cannot-act` of [MSG](../messages.md), naming `unlock` as its `act`, at `$['password']` where the password was not accepted and at `$` where control has failed, carrying in `reason` why.

A client MAY send `unlock` again on the same stream after `cannot-act`.

A device MUST hold a channel unlocked from an `unlocked` it sent while control was protected until the channel ends, whatever happens to the control account meanwhile.

An `unlocked` sent while control was open MUST NOT hold the channel unlocked once control is protected.

A device MUST log every `unlock`, with how it was answered, and the `name` and `version` the client gave in its `hello`.

A device MUST NOT log or retain the password.

> [!NOTE]
> The password crosses only the channel, which [CHN](../channel.md) encrypts, so a listener on the link does not see it. The device it is sent to receives it whole, as [SEC](../security.md) records.
> The channel is what every stream to a device shares, so unlocking it once serves them all.

## What waits on an unlocked channel

On a channel that is not unlocked, a device MUST answer with `locked`, and with nothing else:

| request | stream |
| --- | --- |
| `act` | the power stream of [CTL](power.md) |
| `tamanu-act` | the Tamanu stream of [TMU](tamanu.md) |
| `tailscale-act` naming `sign-in`, `turn-on`, `turn-off` or `log-out` | the Tailscale stream of [TSC](tailscale.md) |
| `load` and `reset` | the curve stream of [CRV](../battery/curve.md) |
| a proposal | the configuration session of [CFG](../network/session.md) |

A device MUST answer `locked` before reading anything of the request beyond its type and, for `tailscale-act`, its act, and MUST NOT carry out, record or verify anything the request asked for.

On a channel that is not unlocked, a device MUST withhold the secrets of its network configuration, as [NET](../network/overview.md) has it.

A device MUST serve every other message on a channel whether or not it is unlocked.

> [!NOTE]
> Reading what a device is and offers stays with the presence token. What changes the device, and the secrets that would let someone act as it on a site's networks, wait for the password.
> The Tailscale network check and ping test the network and change nothing, so they stay with the presence token.

## Message types

| type | sent by | on | carries |
| --- | --- | --- | --- |
| `unlock` | client | an unlock stream, as the first message, and again after `cannot-act` | `password` |
| `unlocked` | device | the unlock stream | nothing beyond `type` |
| `cannot-act` | device | the unlock stream | as [MSG](../messages.md) has it |
| `locked` | device | the stream that carried the request | nothing beyond `type` |
