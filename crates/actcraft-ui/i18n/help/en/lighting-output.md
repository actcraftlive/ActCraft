# Lights: DMX output

ActCraft sends DMX over the network (Art-Net, sACN) or a USB cable.

## A USB-DMX cable {#usb-cable}

For a simple USB-RS485 cable (FTDI, "Open DMX" style):

1. Plug in the cable and the light. Note the light's DMX address (on its display).
2. Settings > Lighting > **Add output**: choose **USB cable** and the cable's port (for example
   COM5 on Windows).
3. Lighting > Fixtures: patch the light at its address (see [fixtures](fixtures)).

An Enttec DMX USB Pro or similar interface: choose **USB interface** instead.

## Art-Net and sACN {#network}

![Settings, Lighting tab: DMX outputs and DMX in](lighting-settings.png)

**Add output** with Art-Net or sACN sends a universe to a node on the network. **Find Art-Net nodes**
looks for Art-Net nodes.

## Checking the levels {#levels}

Lighting > DMX monitor shows every channel of a universe and lets you set one by hand. Lighting >
Blackout darkens everything at once; the master in the Presets window dims all.

## DMX in {#dmx-in}

Settings > Lighting can also receive DMX over Art-Net and sACN from a desk. The DMX monitor shows
what comes in, and a channel can run a command when it goes up past half (a trigger). Like a
remote action, a trigger can act on one preset, hit, cue list, cue, sequence or macro, chosen
under **Acts on**.

**Safety:** a moving head moves as soon as it gets levels. Make sure nobody stands in its way.

## WLED LED strips {#wled}

LED strips and matrices running WLED are found on the network: Settings > Lighting, **Find WLED
devices**. Each one is listed with its name, address, number of LEDs and segments. A device that
does not answer the search (another subnet, a network that blocks mDNS) can be added by its
address under **Also at the address**. Nothing is sent to the device from here.

In the Fixtures window, **WLED LEDs** lets a whole device or one of its segments show what a
fixture sends: its colour and brightness, blackout and master included. ActCraft sends over
WLED's realtime protocol (UDP port 21324) and changes none of the device's settings; two
seconds after ActCraft stops sending, the device goes back to its own effect. The device's own
brightness setting still applies.

A strip set up in WLED to receive E1.31 (sACN) or Art-Net already works as a fixture through an
output above.

The presets saved on a device are listed with it. Pick one under **Its presets** and **Add to
the show**: it is kept as "device: preset" under **WLED presets in this show**, where **Recall** tries
it. A pad, a remote action, a controller button or a DMX trigger recalls it with **Recall a WLED
preset** and the preset under **Acts on**, so the device runs its own effect on its own clock. A cue recalls one too: pick it under the cue's
**Also** in the Presets window ("Recall ..."); a song's light cues then recall it at their bar. While
a fixture sends to the same LEDs, the fixture's colour wins.
