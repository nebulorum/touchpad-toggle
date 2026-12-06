# touchpad-toggle

A single command that turns the touchpad on Tuxedo and TongFang/Uniwill 
laptops (`i2c-UNIW0001:00`) on and off at the firmware level.

No daemon, no D-Bus, no Wayland/GNOME integration, no async runtime: the
binary finds the touchpad, sends one HID feature report, and exits.

## How it works

The enable/disable state is a HID feature report on the touchpad's `hidraw`
node, read and written through the `HIDIOCGFEATURE`/`HIDIOCSFEATURE` ioctls.

The report id of that feature is assigned by the firmware and differs between
hardware revisions (e.g. `7` on a GM7PX9N, `6` on a GM1IPA0N-style board), so
instead of hard coding it, the tool extracts it at runtime from the device's
HID report descriptor: it locates the Digitizer *Surface Switch / Surface
Button Switch* collection and takes the id of the `Report ID` item that
follows it. The detected id is then validated with a state read before being
accepted. `--report-id` overrides detection when needed.

## Usage

```console
$ touchpad-toggle status
state: on
device: /dev/hidraw0
report id: 6

$ touchpad-toggle off    # firmware turns off touchpad + lights the LED
$ touchpad-toggle on
$ touchpad-toggle toggle
```

Non-zero exit code on failure, so it is safe to use in keyboard shortcuts and
scripts. Bind `touchpad-toggle toggle` to a hotkey in your desktop
environment.

## Building

With Nix:

```console
$ nix build .#touchpad-toggle
$ ./result/bin/touchpad-toggle status
$ nix run .# -- toggle
```

`nix develop` gives a shell with cargo, rustc, clippy, rustfmt and libudev;
`nix flake check` builds the package (including unit tests).

With plain cargo — requires Rust and libudev headers (`libudev-dev`/`systemd-devel`):

```console
$ cargo build --release
```

## Installing

```console
$ sudo install -m755 target/release/touchpad-toggle /usr/bin/
$ sudo install -m644 rules/99-touchpad-toggle.rules /lib/udev/rules.d/
$ sudo udevadm control --reload && sudo udevadm trigger
```

The udev rule grants read and write access to the device node so the command works without
sudo. After reloading the rules, re-plug is not needed: `udevadm trigger`
applies the new mode.

Note: firmware resets the feature on suspend. If you want the state restored
after resume, add a tiny `/lib/systemd/system-sleep/` hook script — no code in
this repository is required for that.

## Crates

| Crate                | Purpose                                                |
| -------------------- | ------------------------------------------------------ |
| `touchpad-toggle-lib` | device discovery, descriptor report id detection, state |
| `touchpad-toggle`     | the CLI binary                                          |

## Credits

Structure, state handling and ioctl wrappers follow
[tongfang-touchpad](https://github.com/bobozaur/tongfang-touchpad) by Bogdan
Mircea (MIT). The report descriptor using logic of 
C++ driver [tuxedo-touchpad-switch](https://github.com/tuxedocomputers/tuxedo-touchpad-switch)
by Werner Sembach (TUXEDO Computers GmbH, GPL-3.0-or-later).
