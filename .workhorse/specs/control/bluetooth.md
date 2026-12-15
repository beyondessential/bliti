---
id: BTC
---

# Bluetooth control

A client asks a device to turn its Bluetooth off or back on through a Bluetooth stream, and the [USER button](../overview.md#user-button) puts a device whose Bluetooth is off on the air for a while, so that an operator at the device can turn it back on.

The device's Bluetooth is reported by [NFO](../device-info.md) as `bluetooth` and `bluetooth-window-left`.

The Bluetooth stream is a stream role beyond those of [MSG](../messages.md), established as [MSG](../messages.md) requires by which end opened the stream and by its first message.

This spec applies to a device not in [provisioning mode](../overview.md#provisioning-mode), which goes on the air as [PRV](../provisioning/overview.md) specifies whatever its Bluetooth is.

## On and off

A device's Bluetooth is on or off.

A device MUST keep whether its Bluetooth is on or off across a restart of its bliti software, a reboot and a loss of power.

A device whose Bluetooth has not been turned off since it was last provisioned, as [RUN](../provisioning/run.md) has it, MUST hold it on, and provisioning clears the setting as [PDSK](../provisioning/disk.md#installing-the-itis-software) has it.

A device that cannot read whether its Bluetooth is on or off MUST hold it off.

While its Bluetooth is on, a device advertises as [ADV](../discovery.md) specifies.

While its Bluetooth is off, a device MUST NOT advertise and MUST NOT accept a connection, except during a window.

A device whose Bluetooth is off MUST go on running everything else it runs, its shutdown before its battery runs out under [LOW](../battery/shutdown.md) included.

> [!NOTE]
> Bluetooth off is for a device managed by other means, such as its network and Tailscale, whose administrator does not want it on the air.
> A device that forgot it on a reboot would put itself back on the air after any power cut, without anyone choosing to.
> Holding it off where the setting cannot be read costs a press of the USER button; holding it on would put a device back on the air that somebody took off it.

## The window

A press of the USER button on a device whose Bluetooth is off MUST open a window of ten minutes in which the device advertises as [ADV](../discovery.md) specifies and accepts connections.

A press of the USER button during a window MUST restart the window, from the press.

A device MUST ignore a press of the USER button while its Bluetooth is on.

A device MUST ignore a press of the USER button while it is going away, as [CTL](power.md) has it, since a window would put it back on the air while it is ending every connection.

When a window ends, a device MUST stop advertising, and MUST end every connection as [Ending every connection](#ending-every-connection) has it, with `cause` `window-ended`.

A window ends ten minutes after the press that opened or last restarted it, whether or not a client is connected, and on a reboot or a loss of power.

A device MUST keep a window, and the time it has left, across a restart of its bliti software.

A device that cannot tell how long it has been running MUST NOT open a window, and MUST end one that is open.

> [!NOTE]
> Pressing the button needs the device opened, which is what makes turning Bluetooth back on a matter of physical access rather than of holding the QR code.
> A window is a hard limit so that a device left with a client connected does not stay on the air indefinitely.

## The acts

A device MUST list an act only where it can carry it out now, by this table.

| act | effect | listed while |
| --- | --- | --- |
| `turn-off` | turns the device's Bluetooth off | its Bluetooth is on, or during a window |
| `turn-on` | turns the device's Bluetooth on | during a window |

A client MUST ignore an act in `bluetooth-acts` that it does not recognise.

> [!NOTE]
> `turn-off` during a window takes the device off the air at once, rather than leaving it on the air until the window runs out.

## The exchange

A client MUST open a Bluetooth stream by opening a stream whose first message is `bluetooth`.

A device MUST answer `bluetooth` with `bluetooth-acts`, carrying as `acts` an array of the acts it can carry out now.

A device MUST send `bluetooth-acts` on every open Bluetooth stream each time the acts it can carry out change.

A client MUST ask for an act by sending `bluetooth-act` on the Bluetooth stream, carrying as `ACT` a critical member naming the act.

A device MUST answer every `bluetooth-act` exactly once, with `cannot-act` of [MSG](../messages.md) where it will not carry the act out, and otherwise with `bluetooth-accepted`.

A device MUST refuse an act it did not list, at `$['act']`, and every act asked for once it has accepted `turn-off`, accepted an act of [CTL](power.md) or begun a shutdown under [LOW](../battery/shutdown.md), at `$`.

A device MUST have kept the change an act makes, as [On and off](#on-and-off) requires it to be kept, before it answers `bluetooth-accepted`, and MUST refuse the act, at `$`, where it cannot.

A device MUST serve any number of Bluetooth streams at once, on one channel or across several.

> [!NOTE]
> The selector is critical because each act changes whether the device can be reached at all, as the `act` of [CTL](power.md) changes whether it is running.

## Turning off

Once it has accepted `turn-off`, a device MUST hold its Bluetooth off, and MUST end every connection as [Ending every connection](#ending-every-connection) has it, with `cause` `manual-control`.

Accepting `turn-off` during a window MUST end the window.

## Turning on

Once it has accepted `turn-on`, a device MUST hold its Bluetooth on, MUST end the window, and MUST leave every connection open.

## Ending every connection

A device ending every connection for its Bluetooth MUST send `going-away` of [CTL](power.md), carrying as `act` `bluetooth-off` and the `cause` the section asking for it gives, on the `default` feed of every channel where that feed is open.

A device MUST end every connection once it has sent `going-away` on each, and MUST end every connection even where it cannot send `going-away` on some channel.

A device MUST then stop advertising.

## Logging

A device MUST log every act asked for, with whether it was accepted, and the `name` and `version` the asking client gave in its `hello`.

A device MUST log every press of the USER button that opens or restarts a window, and every end of a window.

## Message types

| type | sent by | on | carries |
| --- | --- | --- | --- |
| `bluetooth` | client | a Bluetooth stream, as the first message | nothing beyond `type` |
| `bluetooth-acts` | device | the Bluetooth stream | `acts` |
| `bluetooth-act` | client | the Bluetooth stream | `ACT` |
| `bluetooth-accepted` | device | the Bluetooth stream | nothing beyond `type` |
| `cannot-act` | device | the Bluetooth stream | as [MSG](../messages.md) has it |
