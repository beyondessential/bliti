---
id: WEB
---

# Web application

The web application is a client that runs in a browser: it reads a QR code, finds the device the code belongs to, and opens a channel to it.

The application MUST name itself Tamanu Iti, as its title on the screens for reaching a device and as the name it is installed under, and MUST call the device it reaches an Iti on those screens.

## Reaching a device in steps

Until a channel opens, the application MUST show three steps, scanning the code, finding the Iti and connecting, marking those done and naming the current one.

Each step MUST offer one thing to do as its primary action.

Where the browser cannot open a channel at all, the application MUST say so, and MUST NOT show the steps or offer anything else, other than the fake device as [The fake device](#the-fake-device) has it.

## Borrowed terms

| term | meaning |
| --- | --- |
| secure context | A browsing context a browser considers safe enough to expose powerful features to. An `https://` origin satisfies it, as does `http://localhost`. |
| chooser | The picker a browser may present in place of the advertisements themselves, from which a person selects the one device a page may talk to. |

## Reading a QR code

The application MUST accept a payload by either path: capturing the code with the camera, or the operator entering the code's text, each read as [QR](qr-code.md) specifies.

The application MUST offer opening the camera as the first step's primary action, and MUST offer entering the code's text under a section, Advanced, that stays closed until the operator opens it.

The application MUST go on reading from the camera until it reads a payload or the operator cancels.

Where the camera cannot be opened, the application MUST say so and offer to try again.

Where a code is not a payload the application reads, the application MUST say so beneath the camera, which goes on reading, or beside the text entered.

The application MUST treat a payload identically however it arrived, including one it held from before, as [Remembering devices](#remembering-devices) and [After a reload](#after-a-reload) have it.

> [!NOTE]
> A code is best read with the camera from as far away, and at as small a size, as the camera application of the device it runs on reads the same code. The operator holds the phone where the code is legible to that camera, and a page that reads less would send them looking for a fault in the code.

## Exporting the QR code

The application MUST offer a QR code it has read for download as an SVG image of the code [QR](qr-code.md) specifies.
The image MUST carry the code alone, with its quiet zone, dark modules on a light ground.
The image MUST NOT state a physical size.

The downloaded file MUST be named after the last four characters of the encoded payload of [QR](qr-code.md), as `bliti-` followed by those characters and `.svg`.

> [!NOTE]
> This is how a scuffed code is reprinted with only a phone to hand: the payload is read from the remains of the code and printed again.
> Those characters fall wholly within the key fingerprint, so the name gives away nothing secret.

## Finding the device

The application MUST compute the local names of [ADV](discovery.md) that the device whose QR code it has read may advertise: one for each version marker it implements that reads the code's payload version, as [VER](version.md) has it.

Before offering the chooser, the application MUST show the operator the name for the highest of those markers, and that it should be the only device listed.

Beside the means of finding the device, the application MUST offer to read a different code, and to save the code it holds for reprinting, as [Exporting the QR code](#exporting-the-qr-code) has it.

Where the browser offers a chooser rather than the advertisements themselves, the application MUST filter that chooser by those exact local names alone, and MUST ask for access to the service of [ADV](discovery.md) alongside the filter.

The application MUST match the device picked against the QR code as [ADV](discovery.md) specifies before it sends that device anything.

Once a device is picked, the application MUST say that it is connecting until the channel opens or fails, and MUST offer to cancel, which abandons the attempt and returns to finding the device.

Where the chooser closes without a device picked, the application MUST tell the operator that, if their device was not listed, it may be off or out of range, and MUST let them open the chooser again.

Where a channel closes other than by the operator disconnecting, and other than as [When the device goes away](#when-the-device-goes-away) has it, the application MUST say that the connection was lost, and MUST let the operator find the device again.

> [!NOTE]
> Filtering the chooser puts the device whose QR code was read in front of the operator, rather than every bliti device in range, and showing the name first tells them which device to expect there.
> A chooser matches a filter against the host's record of a device, not against what the device advertises. A host that has once resolved a device's services reports those in place of the services it hears advertised, so a record from a time the device was not offering its service would hide it from a chooser filtered on that service, and only a connection could correct the record. The names alone already narrow the chooser to the one device.
> The browser does not say why a chooser closed with nothing picked, so the application cannot tell an empty list from an operator who dismissed it.

## Remembering devices

Once a channel to a device has opened, the application MUST remember that device, by keeping its payload together with the `hostname` it last reported, as [NFO](device-info.md) has it.

The application MUST keep the devices it remembers for the life of the tab, so that a reload or a restored tab keeps them and closing the tab forgets them.

The application MUST remember at most three devices, forgetting the one whose channel opened least recently to make room for another.

The application MUST forget a remembered device whose payload it can no longer read, as after an update that drops the payload's version.

Where it holds no payload, the application MUST list the devices it remembers above the means of reading a QR code, the one whose channel opened most recently first.
Each MUST be listed by its hostname and the last four characters of the encoded payload of [QR](qr-code.md), or by those characters alone where the device has reported no hostname.

Choosing a remembered device MUST hold its payload as though it had just been read, and the application MUST then find the device as [Finding the device](#finding-the-device) specifies, the operator opening the chooser as for any other payload.

Wherever the application shows a payload it holds that is a remembered device's, it MUST show that device's hostname with it.

> [!NOTE]
> A device is remembered only once a channel to it has opened, so a mistyped code, or one for a device never reached, stays off the list.
> The chooser is opened by the operator every time, because a browser offers it only in answer to a gesture. Remembering a device saves reading its code again, not picking it in the chooser.

## After a reload

Where the page is reloaded while a channel is open, or while the device carries out an act as [When the device goes away](#when-the-device-goes-away) has it, the application MUST come back holding that device's payload, ready for the operator to find it again.

Where the page is reloaded otherwise, or where it can no longer read that device's payload, the application MUST come back holding no payload.

> [!NOTE]
> A reload ends the channel, and any attempt to reach a device coming back ends with it. The payload is kept, so finding the device again is one pick in the chooser.

## Opening the channel

The application MUST run the handshake of [CHN](channel.md) with the pre-shared key derived from the presence token read from the payload, and the key fingerprint read from it.

The application MUST NOT run the memory-hard derivation of [KEY](key-schedule.md).

> [!NOTE]
> A client reads the token from the payload rather than deriving it, so nothing in a client needs the argon2id parameters or the memory they ask for. The pre-shared key, the handle and the fingerprint a client does compute are fast derivations.

## When the device goes away

The application MUST treat `accepted` for an act it asked for as it treats `going-away` for that act, as [CTL](control/power.md) specifies both.

On either, the application MUST say that the act is under way, as restarting bliti, rebooting or shutting down, and MUST keep the QR code it read.
On a `going-away` whose cause is `low-battery`, the application MUST also say that the device is shutting down because its battery is low.
While it says so, the application MUST show the Status screen of [STAT](status-screen.md), keeping its title and the device's software identity, MUST show the act under way in place of its rows and Advanced, and MUST offer to disconnect beside the title.
The application MUST NOT say that an act has completed.

After a `restart` or a `reboot`, the application MUST reconnect to the same device on its own once the channel has closed, without offering the chooser, and MUST go on trying until the channel is open again.
While it tries, the application MUST go on saying that the act is under way.
Disconnecting MUST stop it trying.
Once the channel is open again, the application MUST stop saying so and show the Status screen.
The application MUST stop trying once a device that has not come back is unlikely to, and MUST then say that the device has not come back and offer to find it again.
Where the browser cannot reach the device again without the chooser, the application MUST offer to find it again.

After a `power-off`, the application MUST go on saying that the act is under way for a moment once the channel has closed, long enough to be read, unless the operator disconnects first, and MUST then stop saying so and offer to find the device again, as after any closed channel.
The application MUST NOT reconnect on its own after a `power-off`.

> [!NOTE]
> The browser keeps the device the operator picked, so reaching it again needs no chooser and no tap, provided it comes back under the same Bluetooth address. One that comes back under another is a device the browser has not been given, and only the chooser can give it.
> An act accepted is not an act done: the device may fail to carry it out after it has said it is going, and nothing is left connected to say so. Saying only that the act is under way stays true either way.
> A client told of a restart or reboot reconnects whether or not it asked for the act, so every operator watching a device is watching it again once it is back.

## While the page is hidden

Where the channel closes while the page is hidden, or within a moment of it being shown again, other than as [When the device goes away](#when-the-device-goes-away) has it, the application MUST hold the screen the operator was on and what it showed, and MUST NOT say the device was lost.
Once the page is shown again, the application MUST reconnect to the same device on its own, without offering the chooser, saying that it is reconnecting, and MUST return the operator to the screen they were on once the channel is open again.
Disconnecting MUST stop it reconnecting.
The application MUST stop trying once a device that has not answered is unlikely to, and MUST then say that the device was lost and offer to find it again.
Where the browser cannot reach the device again without the chooser, the application MUST say that the device was lost and offer to find it again.

> [!NOTE]
> A phone may end the Bluetooth link of a browser it has put in the background, and a page cannot hold it open. A browser that froze the page may end it only as the page comes back, which is why a drop just after the page is shown counts too. Without this, a technician who steps into another app and back would meet a lost device.

## The device password

The application MUST ask for the device password where the operator does something the channel must be unlocked for under [CPW](control/password.md), at the place they do it, and nowhere else.

The application MUST ask only where the device reports `control-protection` as `password`, as in [NFO](device-info.md), and the channel is not unlocked, or where the device has answered with `locked`.

Where what the operator does is confirmed, the application MUST ask within the confirmation, so that confirming and giving the password are one step.

Otherwise, the application MUST ask beneath the control the operator used, where the screen would show a confirmation, offering to go ahead in the words of that control, and to cancel.

The application MUST unlock the channel with the password given, and MUST then carry on with what the operator asked for, without asking them to confirm it again, unless they have cancelled it meanwhile.

Where the device answers `unlock` with `cannot-act`, the application MUST keep asking where it asked, render the reason as the device wrote it, and let the operator try again.

Where the device answers with `locked`, the application MUST ask again where the operator asked for what was refused, keeping whatever they had entered.

Once the device has unlocked the channel, the application MUST NOT ask again on any screen, and MUST behave as it does with a device whose control is open until the channel ends.

The application MUST discard the password once the device has answered it, the operator cancels, or the channel ends, MUST NOT keep it in any storage, and MUST mark the field so that the browser does not offer to save it.

The application MUST name the control password as the device password, and MUST NOT name the control account.

> [!NOTE]
> The device holds a channel unlocked until it ends, so the application has no use for the password after the answer. A reconnect, including the one after a restart the operator asked for, is a new channel and asks again.
> Asking only at the point of use leaves every screen as it is for an operator who came only to look.
> The password is an administrator's login, and the phone entering it may be a site's shared one.

### Withheld secrets

Where the device withholds a secret under [NET](network/overview.md), the application MUST show its field as hidden, and MUST offer beside it to show it, asking there for the device password.

Once the channel is unlocked, the application MUST show every secret as it shows any other field.

The application MUST fill each withheld secret the operator has not replaced from the `configuration` the device sends once the channel is unlocked, and MUST NOT propose a document still carrying a withheld secret.

> [!NOTE]
> A secret the operator types in place of a withheld one is theirs, and the device's copy does not overwrite it.

## Moving between screens

Opening a screen of a connected device from another MUST add an entry to the browser's history, so that the browser's way back returns to the screen it was opened from, as the screen's own way back does.

Going back from the screen a channel opens on MUST leave the application, as it does where no channel is open.

Where the application leaves a screen other than by the operator going back, as on disconnecting or when the device goes away, it MUST take that screen's entry out of the history with it.

## Dev mode

Tapping a screen's title seven times in a row MUST turn dev mode on, and again off.

The application MUST stay in dev mode, or out of it, for the life of the tab.

### Activity

The application MUST keep a record of what it and the device said, and of what it did, for the life of the page.

The application MUST show the record beneath every screen only while it is in dev mode.

### The fake device

Every build of the application MUST carry a fake device: an Iti the application reaches with no channel and no Bluetooth, which answers as a device does.

While in dev mode, the application MUST offer reaching the fake device on the step for reading a QR code, and where it says the browser cannot open a channel at all.

Choosing the fake device MUST hold it as though its code had just been read, and the application MUST then take the operator through finding and connecting to it as for any device, whether or not the browser can open a channel.

While it holds the fake device, the application MUST offer connecting to it in place of the chooser, and MUST NOT offer saving a code for reprinting.

The fake device MUST say that it is fake in its hostname and its software identity, and the application MUST show `FAKE` wherever it would show the last four characters of a payload.

The application MUST otherwise treat the fake device as a device it has opened a channel to, including remembering it, coming back to it after a reload, and recording what it and the fake device said in the record of [Activity](#activity).

The application MUST list the fake device among the devices it remembers only while in dev mode.

Leaving dev mode MUST NOT disconnect the fake device.

The fake device MUST report a fixed set of facts and readings, such that each screen a connected device offers has something to show.

The fake device MUST report its control as protected, MUST unlock a channel with any password, and MUST withhold its network secrets until it does.

The fake device MUST answer every stream the application opens, and every message the application sends on one, as a device would, so that no screen is left waiting.

The fake device MUST accept every act it is asked for, and MUST NOT change what it reports because of one, other than as follows.

The fake device MUST answer a proposed configuration of [CFG](network/session.md) as saving it, and MUST NOT keep it once the session has ended.

On accepting `restart` or `reboot` of [CTL](control/power.md), the fake device MUST go away as a device does, and MUST be reachable again at once.

On accepting `power-off`, the fake device MUST go away as a device does.

Where the application holds no device and the browser cannot open a channel at all, it MUST say so again.

> [!NOTE]
> The fake device is how a deployed build is walked through with no Iti to hand, including on a browser that cannot reach a real one.
> It stands in for the device at the messages of [MSG](messages.md), so the handshake, the streams and the reading of messages are not exercised by it.

## Installation and offline use

The application MUST run without being installed first.

Once loaded, the application MUST remain usable offline for as long as the page stays open.

The application MUST open offline once it is ready offline, holding everything it needs to load with no connection.

Until it is ready offline, the application MUST say that it is not, beside its title on the screen for reading a QR code, and MUST stop saying so once it is.

Where it could not become ready offline, the application MUST try again once the browser has a connection.

The application MUST NOT hold a video for offline use, and a video MUST play from the network.

The application MUST also be installable, such that a browser offers to add it to the device's home screen.

> [!NOTE]
> Running uninstalled lets anyone standing in front of a device provision it.
> Working offline makes a phone that has opened the application before useful at a site with no connectivity, and it costs nothing, because the only transport to a device is the BLE channel of [CHN](channel.md).
> A browser asks for a video in ranges, which a stored copy cannot answer, and holding the videos would add their size to what a phone downloads to become ready offline.
> A browser offers to install the application before it is ready offline, so an operator who installs it and leaves coverage at once has an application that will not open until it is back. Saying so while it is not ready is what tells them to wait.

## Pages

The application MUST serve each of its pages at a path of its own, with the one that reaches a device at the root.

A request for a path that is no page MUST be answered as not found, and MUST NOT be answered with a page.

Once ready offline, the application MUST open each page at its path offline, whether or not the path ends in a slash.

> [!NOTE]
> The application keeps the screens of a page in history state, not in the URL, so a path that names no page has nothing for a fallback to catch, and one would answer a mistyped page with the page that reaches a device.

## Delivery

The bundle MUST be built with a gzip, a brotli, and a zstd encoding beside each file those encodings make meaningfully smaller.

The origin MUST serve whichever of those encodings the browser accepts, and MUST serve the file itself where the browser accepts none.

> [!NOTE]
> The bundle is built once and downloaded by every phone that provisions a device, often on the connection a site has rather than one it would choose. Encoding at build time affords settings far too slow to run per request, and leaves the origin nothing to do but choose between them.
> All three are written because the choice belongs to the browser asking: brotli is the smallest of them on this bundle, zstd decodes fastest, and gzip is understood by everything.
> The wasm module is the bulk of the download, so it is the file this matters most for.

## Secure context

The application MUST be served from an origin that constitutes a secure context.

> [!NOTE]
> Neither the camera nor Bluetooth is available to a page without one.
