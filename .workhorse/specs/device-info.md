---
id: NFO
---

# Device information

A device reports which board it is, the software it is running, and how it is doing, as the facts and readings below.

This spec is the catalogue: which entries a device reports and the subject of each.
Each reader decides how to use them; [VIEW](device-view.md) specifies how ours does.

## Borrowed terms

| term | meaning |
| --- | --- |
| state of charge | How full a cell is, as a proportion of its capacity. Not whether it is charging or discharging, which is its direction of travel. |
| overlay | A virtual network built across whatever physical links a device has, over which a fleet is reached. |
| tailnet | The network of machines one organisation's Tailscale account holds. |
| Tamanu | The health records system installed on the device, made of several services. |
| required service | A service an installation of Tamanu requires to be running. An installation also requires some services to be absent. |
| throttling | A platform limiting its own processor, typically for heat or for supply voltage. |
| HAT EEPROM | The memory on the identification pins of a board fitted to a Raspberry Pi's header, from which the Pi's firmware publishes that board's vendor, product and version to the operating system at boot. |
| TPM | A Trusted Platform Module, as [BID](board-id.md) has it. |
| case switch | The lever switch on a Tamanu Iti's HAT that the closed lid of its case holds down. |
| provisioning medium | The removable disk carrying the system a board is provisioned from, at assembly or for repair. |
| boot identifier | The random identifier the kernel gives each boot. |

## The topic

A device MUST send its facts and readings on the topic `default`.

## Facts and readings

A device reports on itself in `fact` and `reading` messages, within the envelope of [MSG](messages.md).

Both are ordinary feature message types: either end may send them, and an end with nothing to do about one received treats it as the no-op [MSG](messages.md) requires.

A `fact` is something true about the device.
A `reading` is a measurement, whose history is worth keeping.

The two are one shape, separated only by the catalogue that names them.

| member | type | required | meaning |
| --- | --- | --- | --- |
| `at` | number | yes | milliseconds since the sender booted, when it was taken |
| `fact` or `measurement` | string | yes | the entry's name in the catalogue below; `fact` on a `fact`, `measurement` on a `reading` |
| `traits` | object | yes | the entry's subject, as below |
| `kind` | string | yes | the type of the value |
| `unit` | string | no | the unit the value is in |
| `value` | any | no | the value |

A receiver MUST treat `at` as meaningful only relative to other `at` values from the same sender.

A device MUST send one message per fact or reading, at a cadence suited to the entry it reports.

> [!NOTE]
> Times are measured from boot rather than from an epoch because a device in the field may have no set clock and no way to reach one.
> The two catalogues are separate and may name the same thing: a fact and a reading of one name are different things.

### Batches

A device MUST send its facts and readings on a feed in batches, and MUST end each batch with `end-of-batch`, which carries nothing beyond `type`.

The first batch on a feed MUST carry every entry the device holds when the feed opens.

A device MUST send as one batch the entries it takes together: every reading taken at one moment, or every fact that changed together with each entry the change ends.

> [!NOTE]
> The end of the first batch tells a reader it holds what the device holds, so an entry still missing then is one the device does not report, not one yet to arrive.
> A reader that applies a batch whole never shows the moment between an entry ending and the one that replaces it, as an address moving from one interface to another.

### What a message is about

`traits` names the subject of a fact or reading.

A trait either distinguishes the instance a measurement was taken on, or describes the measurement.

A distinguishing trait MUST be a dimension the sender could aggregate across: one that slices its catalogue entry into instances which can meaningfully be summed, ranked or compared.

A descriptive trait says something about the measurement without separating it from anything else the same measurement is taken on.

A trait's value MAY be of any JSON type, and MUST be an object where the trait has more than one thing to say.

A member that only qualifies another trait MUST sit inside that trait rather than beside it.

Where the sender holds a piece of information a trait could carry, it MUST send it rather than leave it implied.

> [!NOTE]
> Two measurements that merely resemble each other are two catalogue entries rather than one entry and a trait, because re-combining their instances would mean nothing.

### Telling entries apart

A device MUST emit entries a reader can tell apart: two entries that are about different things MUST differ somewhere in the messages that carry them.

A device MUST NOT rely on the order entries arrive in to distinguish them.

An entry is told apart from another by its name, its `kind` and its distinguishing traits, and, where the catalogue below lists it as one entry per value held, by its `value` as well.

> [!NOTE]
> How a reader groups entries, and which of them it treats as one thing measured over time, is the reader's own business. The device's obligation is only that its entries are distinguished well enough for a reader to do that unambiguously.
> An interface commonly holds an IPv4 address and more than one IPv6 address, a global one and a unique local one among them, so its addresses share a name, a `kind` and every trait, and only their values separate them.

### Status

The `status` trait says how the datum stands: whether there is a value, and where the measurement has a notion of being in difficulty, its verdict on the thing measured.

| `is` | meaning | `value` |
| --- | --- | --- |
| `passed` | the measurement was taken and the thing it measures is well | present |
| `warning` | the thing it measures is degraded, but not gravely | present |
| `failed` | the thing it measures is unwell | present |
| `skipped` | a precondition was not met, so nothing was measured | absent |
| `broken` | the measurement was attempted and errored | absent |
| `ended` | the entry no longer applies, as a hotspot that has stopped does not | absent, except on an entry told apart by its value |

Every fact and reading MUST carry the `status` trait.

An entry MUST carry `value` where `is` is `passed`, `warning` or `failed`, and MUST NOT carry it where `is` is `skipped` or `broken`.
An entry MUST carry `value` where `is` is `ended` only where it is told apart by its value, and then MUST carry the value that no longer holds.

`status` MUST carry `reason` where `is` is anything but `passed`, and MUST NOT carry it where `is` is `passed`.

`reason` is free text, in the sender's own words, explaining the status.

A device MUST report `warning` or `failed` only where the measurement has a notion of being in difficulty.

> [!NOTE]
> The status is the datum's and not the device's: `passed` against a throughput reading says the figure is sound, not that the link is quiet. That lets every entry carry a status while a busy link stays no kind of warning.
> `skipped` and `broken` both leave the value absent and both say nothing about the device, but they are different things to whoever is looking: one is a measurement this platform cannot make, the other is one that should have worked and did not.
> The first five are the vocabulary BES software already reports checks in, so an operator meets the same words here as elsewhere. `ended` has no counterpart there, because a check does not stop existing.
> `reason` is free text because the useful part of a failure is the part nobody anticipated: a path, a permission, an errno. A code would carry the half that was foreseen and drop the half worth reading.

### Values

`kind` names the type of the value, and its vocabulary is open.

This catalogue uses:

| `kind` | value | unit |
| --- | --- | --- |
| `text` | a string with no numeric meaning | none |
| `boolean` | `true` or `false` | none |
| `fraction` | a number from 0 to 1 inclusive, a proportion of a whole | none |
| `quantity` | a measurement | required |
| `duration` | an elapsed time | `seconds` |
| `datetime` | an instant, as [RFC 3339](https://www.rfc-editor.org/rfc/rfc3339) | none |
| `ipv4`, `ipv6` | an internet address | none |

A `fraction` carries its own scale.

A `quantity` carries none, and a reader has one for it only where its `limits` trait gives it one or another entry in the catalogue is its total.

A `unit` MUST be named in full, and MUST NOT be abbreviated.

A sender MUST round a numeric `value` to at most four decimal places.

> [!NOTE]
> An abbreviated unit is presentation, and an ambiguous one is worse than none: `B/s` and `bps` differ by a factor of eight and are routinely written for each other. How a reader writes the unit, and the magnitude it shows the value at, is the reader's.
> Rounding nearly halves the compressed size of the values, and no reading this protocol carries is meaningful past four places.

## What a device reports

A device MUST report every entry below that its hardware and operating system can answer for.

Where the hardware an entry measures is not fitted, a device MUST omit the entry entirely rather than report it absent.

Where the hardware is fitted and the measurement errored, a device MUST report the entry as `broken`.

Where a device stops reporting an entry it has sent on a feed, it MUST send that entry on the feed once more as `ended`, carrying everything that told it apart, and MUST then leave it out.
A reader MUST drop an entry it receives as `ended`.

> [!NOTE]
> Leaving an entry out says nothing to a reader already holding it, so without the last message a hotspot that has stopped would go on showing as running.

Where the hardware is fitted and a precondition for measuring it was not met, a device MUST report the entry as `skipped`.

> [!NOTE]
> A platform that cannot answer for something, or a privilege the device does not hold, is a measurement never attempted rather than one that failed, and an operator chasing a blank tile is served by knowing which.

### Facts

| `fact` | kind | traits | reports |
| --- | --- | --- | --- |
| `hostname` | `text` | — | the name the system answers to, from the kernel |
| `product` | `text` | — | the product the device is, as [Product](#product) has it |
| `board` | `text` | `short` | the board's model, falling back to the machine's vendor and product |
| `board-revision` | `text` | — | the board's revision, or the machine's version |
| `os` | `text` | `short` | the operating system and its version |
| `kernel` | `text` | — | the kernel version |
| `last-boot` | `datetime` | — | the instant the device booted |
| `network-address` | `ipv4`, `ipv6` | `interface` | one entry per address held |
| `wired-carrier` | `boolean` | `interface` | whether a wired interface has carrier, as [LINK](network/attachment.md) has it: `true` where a cable is plugged in and the link is up |
| `wireless-network` | `text` | `interface`, `security`, `channel` | the wireless network an interface is joined to |
| `hotspot` | `text` | `channel`, `passphrase` | the network the device's hotspot advertises |
| `tailscale-state` | `text` | — | how the device stands in Tailscale, as below |
| `tailscale-name` | `text` | — | the name the device is reached by over Tailscale |
| `tailnet` | `text` | — | the tailnet the device is a member of |
| `tailscale-key-expiry` | `datetime` | — | the instant the device's sign-in lapses |
| `tamanu-state` | `text` | — | whether Tamanu is running as it is configured to, as below |
| `tamanu-web-version` | `text` | — | the version of Tamanu's web application |
| `tamanu-facility-server-version` | `text` | — | the version of Tamanu's facility server |
| `bluetooth` | `text` | — | whether the device's Bluetooth is on, as [Bluetooth](#bluetooth) has it |
| `bluetooth-window-left` | `duration` | — | how long the window that has the device on the air has left to run, as [Bluetooth](#bluetooth) has it |
| `cpu-frequency-max` | `quantity`, `hertz` | — | the speed the processor is capable of |
| `memory-total` | `quantity`, `bytes` | — | memory fitted |
| `filesystem-total` | `quantity`, `bytes` | `filesystem` | the size of each filesystem |
| `channel-clients-max` | `quantity`, `clients` | — | how many clients the device can hold a channel open to at once, its slots of [CHN](channel.md) |
| `case-closed` | `boolean` | — | whether the device's case is closed, as [Case](#case) has it |
| `case-last-opened` | `datetime` | `boot`, `found` | the latest opening of the case, as [Case](#case) has it |

### Readings

| `measurement` | kind | traits | reports |
| --- | --- | --- | --- |
| `cpu-usage` | `fraction` | — | processor in use across all cores |
| `cpu-frequency` | `quantity`, `hertz` | — | the speed the processor is running at |
| `memory-usage` | `fraction` | — | memory in use |
| `filesystem-usage` | `fraction` | `filesystem` | how full each filesystem is |
| `network-throughput` | `quantity`, `bytes/second` | `interface`, `direction` | throughput per interface and direction |
| `hotspot-clients` | `quantity`, `clients` | — | how many clients are joined to the hotspot |
| `temperature` | `quantity`, `celsius` | `sensor` | each temperature sensor |
| `fan-speed` | `quantity`, `revolutions/minute` | `fan` | fan speed |
| `humidity` | `fraction` | — | the relative humidity of the air inside the case |
| `air-pressure` | `quantity`, `pascals` | — | the air pressure inside the case |
| `light` | `quantity`, `lux` | — | the light falling on the light sensor |
| `power-source` | `text` | — | where the device's power is coming from |
| `battery-charge` | `fraction` | `battery` | the charge left: as [CHG](battery/charge.md) estimates it for a backup supply the device manages, and the state of charge otherwise |
| `battery-voltage` | `quantity`, `volts` | `battery` | cell voltage |
| `battery-direction` | `text` | `battery` | the cell's direction of travel |
| `battery-time-to-empty` | `duration` | `battery`, `margin` | how long the battery can go on carrying the device |
| `battery-time-to-full` | `duration` | `battery`, `margin` | how long until the battery is full |
| `channel-clients` | `quantity`, `clients` | — | how many clients have a channel open to the device, the one it is sent to among them |

### Traits

| trait | members | names |
| --- | --- | --- |
| `interface` | `name`, `route`, `overlay` | a network interface; `route` is `default` on the one carrying the default route, and `overlay` names the overlay where it is one |
| `security` | — | how a wireless link is secured |
| `channel` | `number`, `band`, `width` | the channel a wireless link is on; `band` is named as [HOT](network/hotspot.md) names bands, and `width` is in megahertz |
| `passphrase` | — | the secret a client joins the hotspot with |
| `direction` | — | `in` or `out` |
| `filesystem` | `mount`, `device`, `role` | a filesystem; `role` is `boot` on a boot partition |
| `sensor` | — | which temperature sensor, of which `cpu` is the processor core and `case` the air inside the case |
| `fan` | — | which fan |
| `battery` | `name`, `serial`, `model`, `vendor` | which battery, where a device holds more than one; `name` tells them apart and the rest describe the cell |
| `status` | `is`, `reason` | how the datum stands, as above |
| `limits` | — | marks on the reading's scale, each an object with `at` (number) and `label` (string) |
| `margin` | — | how far either way the reading's value may be off, in its unit |
| `short` | — | a short form of the fact's value, as [Identity](#identity) has it |
| `boot` | `id`, `offset` | the boot something happened in, by its boot identifier, and `offset`, the milliseconds into that boot it happened at |
| `found` | — | `true` where the device found the case so when it started rather than saw it move, and `false` otherwise |

`route`, `overlay`, `security`, `channel`, `passphrase`, a `battery`'s `serial`, `model` and `vendor`, `status`, `limits`, `margin`, `short`, `boot` and `found` are descriptive.
Every other trait distinguishes.

> [!NOTE]
> The default route moves between interfaces, and a reading goes in and out of difficulty constantly. Neither says anything about which thing is being measured, so neither separates one instance of a measurement from another.

## Identity

A device MUST carry the `short` trait on `board` as "Raspberry Pi 5" where the board type its Raspberry Pi revision code carries is of the Pi 5 generation, the Compute Module 5 and the Pi 500 among them, and MUST omit it otherwise.

A device MUST NOT derive the board's `short` by shortening the model.

A device MUST carry the `short` trait on `os`, as the operating system's name followed by its version number where it declares one, from `NAME` and `VERSION_ID` of its os-release file, as "Ubuntu 26.04" is, and as its name alone where it declares none.

> [!NOTE]
> A short form is for a reader with room for little more than which board and which system, and it lets that reader show one without guessing at how to cut down a string whose shape varies by board and distribution.
> The Pi 5 generation is the only one devices ship on. Any other board, Pi or not, has no `short`, and a reader with none shows the fact's value.

## Product

A device MUST report `product` from the first of these that holds of it, and MUST omit `product` where none holds:

| where the device carries | `product` |
| --- | --- |
| a HAT EEPROM identifying the board as a Tamanu Iti | "Tamanu Iti v" followed by the version that HAT EEPROM records, as major and minor joined by a full stop, as "Tamanu Iti v4.0" is |
| a backup supply and a TPM | `broken`, with a reason saying the board carries a TPM but no HAT EEPROM identifying it |
| a backup supply, and neither a TPM nor a HAT EEPROM | "Tamanu Iti v3" |

What a HAT EEPROM holds, and how a board is recognised as a Tamanu Iti from it, is specified under [HAT](hat.md).

> [!NOTE]
> The third generation carries no HAT EEPROM, so it is known by what it lacks, and with nothing to tell its revisions apart it has no minor version.
> A later generation carries both a TPM and an identifying HAT EEPROM, so it reads as the third only where both have failed, and where only its HAT EEPROM is blank or unreadable it is reported broken rather than taken for the third.

## Storage

A device MUST report every filesystem backed by a block device, and MUST NOT report virtual filesystems.

A device MUST report one filesystem per block device, choosing the shortest mount path where several mount the same device.

A device MUST mark a boot partition with the `boot` role.

> [!NOTE]
> Boot partitions are small, written once when the device is imaged, and sit near full for the device's whole life. Marking them lets a reader leave them out of a headline without knowing the mount paths a distribution happens to use.

## Network

A device MUST report physical interfaces, wired and wireless, and the overlay the fleet is reached over.

A device MUST NOT report loopback or other virtual interfaces.

A device MUST report throughput as one reading per interface and direction, and MUST NOT aggregate across either.

A device MUST report `wired-carrier` once for each wired interface, wired meaning a physical interface that is not wireless.

A device MUST report `wired-carrier` for a wired interface whether or not any candidate of [LINK](network/attachment.md) brings it up, and whether or not that candidate's `enabled` is true.

A device MUST report `wired-carrier` as `passed` whether the value is `true` or `false`.

A device MUST report a change in a wired interface's carrier as soon as it observes the change.

A device MUST NOT report `wired-carrier` for a wireless interface.

A device MUST report the wireless network each of its wireless interfaces is joined to, and MUST omit the entry for an interface joined to none.

A device MUST report its hotspot and the clients joined to it, and MUST omit both entries where it runs no hotspot.

A device MUST report the channel of its hotspot and of its wireless link both.

A device MUST report the passphrase its hotspot runs with.

The networks a device joins, and the hotspot it runs, are configured under [NET](network/overview.md).

> [!NOTE]
> An aggregate is a sum a reader can take, and one taken on the device is a figure it cannot break down.
> A device on wireless has its wired candidates off, and the configuration session of [CFG](network/session.md) says nothing of a candidate that is off. `wired-carrier` is how a reader learns a cable is plugged in before switching over to it.
> No cable is an ordinary state of a port rather than difficulty, so a `false` value is `passed`: it is the fact, not a fault.

## Tailscale

A device that runs Tailscale MUST report `tailscale-state`, `tailscale-name`, `tailnet` and `tailscale-key-expiry`, and MUST omit all four where it runs none.

A device on which Tailscale is installed runs Tailscale, whether or not it is up.

`tailscale-state` MUST report one of:

| value | meaning | `status` |
| --- | --- | --- |
| `running` | the device is connected | `passed` |
| `starting` | the device is connecting | `warning`, with a reason saying it is still connecting |
| `stopped` | the device is signed in and turned off | `failed` |
| `needs-login` | the device holds no sign-in | `failed` |
| `expired` | the device's sign-in has lapsed | `failed` |
| `needs-approval` | the device is signed in and an administrator has yet to approve it | `failed` |

A device MUST report `tailscale-state` as `warning` while `running` where Tailscale reports a problem with its connection, with Tailscale's own words as the reason.

> [!NOTE]
> Tailscale's health list also carries advice on the device's configuration, as peers advertising routes the device does not accept. That is no problem with its connection.

A device MUST report a change in `tailscale-state` as soon as it observes the change.

A device MUST report `tailscale-state` as `broken`, with a reason, where it runs Tailscale and Tailscale does not answer.

A device MUST report `expired` where it was signed in and its sign-in has lapsed, and `needs-login` where it holds none.

A device MUST report `tailscale-name`, `tailnet` and `tailscale-key-expiry` as `broken`, with the reason of `tailscale-state`, where `tailscale-state` is `broken`.

A device MUST otherwise report `tailscale-name` and `tailnet` as `passed` in every state in which it holds them, `expired`, `stopped` and `needs-approval` included, and as `skipped` where it holds none, with a reason saying it is not signed in.

A device MUST otherwise report `tailscale-key-expiry` as `passed` where its sign-in lapses in more than seven days, as `warning` where it lapses within seven days, with a reason saying when, and as `failed` where it has lapsed, with a reason saying so.

A device MUST report `tailscale-key-expiry` as `skipped` where its sign-in does not lapse or it holds none, with a reason saying which.

The acts a client asks of Tailscale are specified under [TSC](control/tailscale.md).

> [!NOTE]
> The name and the tailnet are entries of their own, not part of the state, so a device whose sign-in has lapsed still tells a reader which device it is and where it belongs.
> A sign-in that lapses silently takes a device out of reach of the fleet. Warning ahead of it lets an operator renew it while the device can still be reached.
> The interface Tailscale creates is the overlay of [Network](#network), reported there as an interface and here as how the device stands in it.

## Tamanu

A device MUST report `tamanu-state`, `tamanu-web-version` and `tamanu-facility-server-version`, except while it holds no current observation of Tamanu, when it MUST report none of them.

A device holds no current observation before its first look at Tamanu has ended, and after it has stopped looking for want of a session, as [Sampling](#sampling) has it.

> [!NOTE]
> The three are left out and not reported as `broken`, since `broken` says the device could not tell, and here it has not yet tried.
> A client that connects in that gap shows no Tamanu state, and the facts arrive on the feed once the first look ends.

`tamanu-state` MUST report one of:

| value | meaning | `status` |
| --- | --- | --- |
| `running` | every required service is running, no service Tamanu requires to be absent is present, and every service runs the version it is configured to | `passed` |
| `degraded` | some required service is running, and Tamanu is not `running` | `warning`, with a reason saying what is short |
| `stopped` | no required service is running | `failed`, with a reason saying so |
| `absent` | no installation of Tamanu is found | `failed`, with a reason saying none is installed |
| `starting` | a `start` of [TMU](control/tamanu.md) is under way | `warning`, with a reason saying it is starting |
| `restarting` | a `restart` of [TMU](control/tamanu.md) is under way | `warning`, with a reason saying it is restarting |

A device MUST report `tamanu-state` as `broken`, with a reason, where it could not tell whether Tamanu is installed or how it stands.

A device MUST report a change in `tamanu-state` as soon as it observes the change.

A device MUST report the version a service is running as the value of its version entry, and where its instances run different versions, the highest.

A device MUST report a version entry as `warning` where the version running differs from the version configured, or where instances run different versions, with a reason saying which.

A device MUST report a version entry whose service is not running with the version it is configured to run as its value, as `failed`, with a reason saying the service is not running.

A device MUST report both version entries as `skipped`, with a reason saying Tamanu is not installed, where `tamanu-state` is `absent`.

A device MUST report a version entry as `skipped`, with a reason, where it otherwise holds neither a running nor a configured version for the service.

A device MUST report both version entries as `broken`, with the reason of `tamanu-state`, where `tamanu-state` is `broken`.

The acts a client asks of Tamanu are specified under [TMU](control/tamanu.md).

> [!NOTE]
> The web application and the facility server are configured and versioned separately, so each has an entry of its own.
> A device that holds a configured version while nothing runs still tells an operator which version a start will bring up.
> Tamanu may keep serving while a restart happens, so its state alone does not show one under way. `restarting` says an act is under way, as [TMU](control/tamanu.md) has it.

## Bluetooth

A device MUST report `bluetooth`, as one of:

| value | meaning | `status` |
| --- | --- | --- |
| `on` | the device's Bluetooth is on | `passed` |
| `off` | the device's Bluetooth is off, and it is on the air only for a window | `warning`, with a reason saying the device goes off the air when the window ends |

A device MUST report `bluetooth-window-left` during a window, as the time left in the window at the entry's `at`, and MUST report it again each time a press of the USER button restarts the window.

A device MUST report `bluetooth-window-left` as `ended` once its Bluetooth is turned on during a window.

A device MUST report a change in `bluetooth` as soon as it makes it.

The window, and the acts a client asks of Bluetooth, are specified under [BTC](control/bluetooth.md).

> [!NOTE]
> A device can only be reached while its Bluetooth is off during a window, so `off` always means a window is running.
> The time left is a duration from `at` rather than an instant, because the device may have no set clock.

## Power source and battery

`power-source` MUST report one of three values:

| value | meaning |
| --- | --- |
| `via-backup` | external power reaches the device through the backup supply: the ordinary state, and the only one in which a power cut is survived |
| `battery` | external power is absent and the backup supply is carrying the device |
| `bypassing-backup` | external power reaches the device directly, and the backup supply is idle |

A device MUST distinguish the three by a hardware signal reporting whether external power reaches the backup supply, together with the movement of the cell voltage: present is the first, absent with the voltage drifting down is the second, and absent with the voltage entirely static is the third.

A device whose board exposes no such hardware signal MUST omit `power-source` rather than guess at it.

A device MUST report `bypassing-backup` as `warning`, with a reason saying the backup supply is being bypassed.

A device MUST NOT assert `bypassing-backup` until the voltage has been watched long enough to tell drifting from static, and MUST report `battery` until then.

`battery-direction` MUST report one of three values:

| value | meaning |
| --- | --- |
| `charging` | the cell is taking charge |
| `discharging` | the cell is carrying the device |
| `idle` | the cell is doing neither |

A device that measures a battery through a backup supply's own gauge MUST derive `battery-direction` from the movement of the cell voltage, and MUST keep it consistent with `power-source` where that reading exists: `battery` gives `discharging`, `bypassing-backup` gives `idle`, and `via-backup` gives `charging` or `idle` as the cell is taking charge or is full, as [CHG](battery/charge.md) has it.

A device that reads a battery reported by its operating system MUST take `battery-direction` from the battery's own charging state as the operating system gives it: taking charge is `charging`, carrying the device is `discharging`, and doing neither is `idle`.

Where a device derives `battery-direction` from the cell voltage, it MUST report it as `skipped` until the voltage has been watched long enough to establish it.

Where a device takes `battery-direction` from its operating system and the operating system reports the battery but cannot say which of the three holds, it MUST report `battery-direction` as `skipped`.

A device MUST report `battery-charge`, `battery-voltage` and `battery-direction` once for each battery that powers it, whether fitted inside the device or an external supply carrying it, told apart by the `battery` trait.

A device MUST NOT report a battery that powers a peripheral attached to the device rather than the device itself.

A device MUST name each battery in its `battery` trait, and MUST carry the battery's serial, model and vendor where it holds them.

A device that reports a battery through a backup supply it manages itself MUST supply that battery's name, and MUST name a battery fitted inside the device `built-in`.

A device MUST name each battery it reads from its operating system by the model the operating system reports, and MUST instead use the name the operating system knows the battery as where it reports no model or where two batteries would otherwise share a name.

A device that reads its batteries from its operating system MUST omit `power-source`, since an operating system's report of an external supply cannot tell a device fed through that supply from one fed around it.

Where a battery is fitted but no cell voltage can be read for it, a device MUST report `battery-voltage` as `skipped`, with a reason that no voltage is available.

Where a device has both a backup supply's signal and the movement of the cell voltage, and they disagree, it MUST report `power-source` as the hardware gives it, and MUST report `battery-charge` as `warning`, with a reason saying the cell's direction of travel disagrees with the power source.

While a battery is carrying the device, as `battery` gives it for `power-source` or `discharging` for `battery-direction`, a device MUST report its `battery-charge` as `warning` below 0.2 and as `failed` below 0.05, with a reason saying the battery is low.

A device MUST report `battery-time-to-empty` while a battery is carrying the device, and `battery-time-to-full` while it is taking charge, and MUST end each, as above, once that no longer holds.

For a backup supply it manages, a device MUST estimate both as [CHG](battery/charge.md) has it, empty being the floor of [LOW](battery/shutdown.md), and MUST carry `margin` on each.

For a battery it reads from its operating system, a device MUST report both as the operating system gives them, and MUST report either as `skipped` where the operating system reports the battery but gives no such time.

> [!NOTE]
> A device fed directly has a charged battery, a backup supply that answers, and no protection at all: removing its power halts it immediately rather than switching it to the battery. Nothing about this is visible from outside the case, and it is the state an operator reaches by plugging into the more obvious of the two inputs.
> The distinction is in the movement and not the level. A cell under load and an idle cell rest at the same voltage at different charges, while an idle cell's voltage does not move at all and a cell carrying the device drifts down continuously.
> State of charge is not the signal here: it does not begin to move until long after the voltage has.
> A device-managed backup supply names its own cell, since nothing else reports one for it, and naming it for sitting inside the case tells it from an external supply the same device might also report.
> A backup supply's gauge does not report the cell's direction of travel, so a device working from one derives the direction from the voltage; an operating system reports it directly. Either way the direction is reported plainly and only its absence needs a reason, since a standing note that it was derived would say the same thing on every device for its whole life.

## Case

A device MUST report `case-closed` and `case-last-opened` only where its HAT EEPROM records it as a Tamanu Iti v4.0, as [HAT](hat.md) has it, and MUST omit both otherwise.

A device MUST read whether its case is closed from the case switch, on the GPIO line the kernel names `GPIO17`, which reads low while the switch is held down.

A device MUST treat the switch as having moved only once it has held its new position long enough to rule out contact bounce.

A device MUST report `case-closed` as `true` while the case is closed and as `false` while it is open.

A device MUST report `case-closed` as `passed` while the case is closed, and as `warning` while it is open, with a reason saying the case is open.

A device MUST report a change in `case-closed` as soon as it observes the change.

A device MUST report `case-closed` as `broken`, with a reason, where it cannot read the switch.

### The history

A device MUST keep a history of the openings and closings of its case in the file `/var/lib/bliti/case-history.jsonl`, except while running from the provisioning medium, when it MUST NOT keep one.

> [!NOTE]
> Assembly needs the case open, so the openings of a board being provisioned are not worth recording, and the history starts with the system the board is provisioned with.

A device MUST watch the switch for as long as it runs, whether or not it is sampling, and MUST append an entry to the history at each opening and each closing it observes.

A device MUST write each entry durably to storage as soon as it observes the change the entry records.

A device MUST NOT remove or rewrite an entry in the history.

The history holds one JSON object per line, each with these members:

| member | type | meaning |
| --- | --- | --- |
| `event` | string | `opened` or `closed` |
| `time` | string | the instant it happened by the device's clock, as [RFC 3339](https://www.rfc-editor.org/rfc/rfc3339) |
| `boot` | object | `id`, the boot identifier of the boot it happened in, and `offset`, the milliseconds into that boot it happened at |
| `found` | boolean | `true` where the device found the case so when it started rather than saw it move, and `false` otherwise |

When a device starts, it MUST compare the position of the switch with the latest entry in the history.
Where the two differ, or where the history holds no entry and the case is open, it MUST append an entry for the position it finds, at the moment it started, with `found` as `true`.

> [!NOTE]
> A device cannot see its case move while it is not running, so an entry it finds when starting says only that the case moved at some point before.
> The clock of a device in the field may be unset or wrong, so each entry also records which boot it happened in and how far into it. The order of the lines is the order of the events, whatever the clock said.

### The latest opening

A device MUST report `case-last-opened` from the latest `opened` entry in the history: its `time` as the value, its `boot` as the `boot` trait and its `found` as the `found` trait.

A device MUST omit `case-last-opened` where the history holds no opening.

A device MUST report `case-last-opened` as `passed`, and as `broken`, with a reason, where it cannot read the history.

A device MUST report a new `case-last-opened` as soon as it appends an opening to the history, in the same batch as the change in `case-closed`.

## Temperature and processor speed

`temperature` on the `cpu` sensor MUST carry the board's own declared thresholds as its `limits` trait.

`temperature` MUST be `warning` or `failed` only where the board is in difficulty, not merely warm.

A device MUST report `cpu-frequency` as `warning`, with a reason saying the platform is limiting the processor, where the platform reports that it is.

A device MUST NOT infer throttling from `cpu-frequency` being below `cpu-frequency-max`.

> [!NOTE]
> Carrying the board's own thresholds draws the reading against the temperature the board considers hot, rather than against an invented scale.
> Ordinary idle scaling lowers the frequency, so a device that inferred throttling from the two figures would report it on a device that is simply not busy.

## Air and light

A device MUST take the air and light sensors fitted to it from the version its HAT EEPROM records, as [HAT](hat.md) has it, and MUST NOT take them from which devices answer on the bus.

| version | sensor | where | reports |
| --- | --- | --- | --- |
| 4.0 | Bosch BME680 | address `0x77` on the third I²C bus | `temperature` on the `case` sensor, `humidity`, `air-pressure` |
| 4.0 | Lite-On LTR-308ALS | address `0x53` on the third I²C bus | `light` |

A device whose board is not recognised as a Tamanu Iti, or whose version the table does not list, has none of these sensors fitted.

A device MUST report every entry of a fitted sensor as `broken`, with a reason naming the sensor, where the sensor does not answer or answers as a different part.

A device MUST NOT heat the BME680's gas sensor.

`temperature` on the `case` sensor, `humidity`, `air-pressure` and `light` have no notion of being in difficulty.

> [!NOTE]
> Taking the fitted sensors from the version means a sensor that stops answering shows as broken rather than disappearing.
> The BME680 sits on the HAT beside the Pi, so it reads warmer and drier than the room the device is in.
> The LTR-308ALS is lit through the case's vents, so it reads lower than the room's light.
> Its gas heater would warm it further, and the gas resistance it yields means little without Bosch's closed air quality library.

## Sampling

A device MUST begin sampling when it starts and again when a session opens, and MUST stop after thirty minutes during which no session has been open.

A device MUST hold enough recent history of a reading it derives another from to make that derivation.

A device MUST NOT hold readings to send later.

A device MUST choose each reading's update rate to suit the quantity it measures, and a reader MUST NOT assume a fixed interval between readings.

> [!NOTE]
> Sampling before a session opens gives the device something current to send the moment one does, and gives the cell voltage the history its direction of travel is derived from.
> Nothing is kept for replay: a reader that comes back is sent the current entries rather than those accumulated while it was away, as [MSG](messages.md) requires.
