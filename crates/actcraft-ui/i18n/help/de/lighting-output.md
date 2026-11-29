# Licht: DMX-Ausgang

ActCraft sendet DMX über das Netzwerk (Art-Net, sACN) oder ein USB-Kabel.

## Ein USB-DMX-Kabel {#usb-cable}

Für ein einfaches USB-RS485-Kabel (FTDI, „Open DMX“):

1. Kabel und Lampe anschließen. Die DMX-Adresse der Lampe merken (steht auf ihrem Display).
2. Einstellungen > Licht > **Ausgang hinzufügen**: **USB-Kabel** wählen und den Anschluss des
   Kabels (unter Windows zum Beispiel COM5).
3. Licht > Geräte: die Lampe an ihrer Adresse patchen (siehe [Geräte](fixtures)).

Für ein Enttec DMX USB Pro oder ein ähnliches Interface stattdessen **USB-Interface** wählen.

## Art-Net und sACN {#network}

![Einstellungen, Reiter Licht: DMX-Ausgänge und DMX-Eingang](lighting-settings.png)

**Ausgang hinzufügen** mit Art-Net oder sACN schickt ein Universum an einen Knoten im Netz.
**Art-Net-Knoten suchen** sucht nach Art-Net-Knoten.

## Pegel prüfen {#levels}

Licht > DMX-Monitor zeigt alle Kanäle eines Universums und setzt einen von Hand. Licht >
Blackout macht alles auf einmal dunkel; der Master im Fenster Presets dimmt alles.

## DMX-Eingang {#dmx-in}

Einstellungen > Licht kann auch DMX über Art-Net und sACN von einem Pult empfangen. Der
DMX-Monitor zeigt, was ankommt, und ein Kanal kann einen Befehl auslösen, wenn er über die Hälfte
steigt (ein Auslöser). Wie eine Fernaktion kann ein Auslöser auf ein Preset, einen Stoß, eine
Cue-Liste, einen Cue, einen Ablauf oder ein Makro wirken, gewählt unter **Wirkt auf**.

**Sicherheit:** Ein Moving Head bewegt sich, sobald er Pegel bekommt. Achte darauf, dass niemand
im Weg steht.
