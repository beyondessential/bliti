---
id: CTL
---

# Power control

A client asks a device to restart its software, reboot, or power off, through a power stream, and the device tells every client connected to it before it goes.

The power stream is a stream role beyond those of [MSG](../messages.md), established as [MSG](../messages.md) requires by which end opened the stream and by its first message.

## The acts

| act | effect |
| --- | --- |
| `restart` | stops its bliti software and starts it again, leaving the rest of the system running |
| `reboot` | restarts the whole system |
| `power-off` | shuts the system down and stays off |

A device MUST list an act only where it can carry it out.

> [!NOTE]
> A device whose software nothing starts again once it stops cannot restart, and one without the privilege to shut its system down can neither reboot nor power off.

## The exchange

A client MUST open a power stream by opening a stream whose first message is `power`.

A device MUST answer `power` with `acts`, carrying as `acts` an array of the acts it can carry out.

A client MUST ask for an act by sending `act` on the power stream, carrying as `ACT` a critical member naming the act.

A device MUST answer every `act` exactly once, with `accepted` where it will carry the act out, and otherwise with `cannot-act` of [MSG](../messages.md).

A device MUST refuse an act it did not list, at `$['act']`, and every act asked for once it has accepted one, accepted `turn-off` of [BTC](bluetooth.md) or begun a shutdown under [LOW](../battery/shutdown.md), until it has failed to carry that one out, at `$`.

A device MUST serve any number of power streams at once, on one channel or across several.

> [!NOTE]
> An act is a request to do something that cannot be taken back, which is the case [MSG](../messages.md) reserves critical members for: a device that acted on an `act` whose selector it had not read would do something it was not asked to do.
> Several operators may each have a power stream open. The first act accepted is the one carried out, and the refusal each later one receives says so.

## Going away

Once it has accepted an act, a device MUST send `going-away`, carrying as `act` the act accepted, on the `default` feed of every channel where that feed is open, the channel of the client that asked included.

A device MUST also send `going-away`, carrying as `act` `bluetooth-off`, where it ends every connection for its Bluetooth, as [BTC](bluetooth.md) specifies.

`going-away` MUST carry `cause`, saying why the device is going away:

| `cause` | meaning |
| --- | --- |
| `manual-control` | a client asked for the act, on a power stream or a Bluetooth stream |
| `low-battery` | the device is powering off before its battery runs out, under [LOW](../battery/shutdown.md) |
| `window-ended` | the window a press of the USER button opened has ended, under [BTC](bluetooth.md) |

A client MUST treat a `going-away` whose `cause` it does not recognise as it treats one whose cause it does, by its `act`.

A client MUST treat a `going-away` whose `act` it does not recognise as it treats one for `power-off`.

A device MUST end every connection once it has sent `going-away` on each, and MUST then carry the act out.

A device MUST end every connection and carry the act out even where it cannot send `going-away` on some channel.

A device MUST log every act asked for, with whether it was accepted, and the `name` and `version` the asking client gave in its `hello`.

A device MUST log an act it accepted and then failed to carry out, with the reason it failed.

> [!NOTE]
> `going-away` lets every operator watching a device tell a device that is restarting from one that has dropped, and wait for it rather than go looking for a fault.
> The cause tells an operator whether anyone meant the device to go, and a device powered off for its battery from one an operator powered off.
> A client that has declined `default` is not being looked at, so its channel ends as any other channel ends.
> Ending every connection before acting makes the channel close the same way whichever act follows, rather than on however the system happens to wind down.

## Message types

| type | sent by | on | carries |
| --- | --- | --- | --- |
| `power` | client | a power stream, as the first message | nothing beyond `type` |
| `acts` | device | the power stream | `acts` |
| `act` | client | the power stream | `ACT` |
| `accepted` | device | the power stream | nothing beyond `type` |
| `cannot-act` | device | the power stream | as [MSG](../messages.md) has it |
| `going-away` | device | the `default` feed | `act`, `cause`, where `act` is a power act or `bluetooth-off` |
