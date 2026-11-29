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

## WLED-LED-Streifen {#wled}

LED-Streifen und -Matrizen mit WLED werden im Netzwerk gefunden: Einstellungen > Licht, **WLED-Geräte
suchen**. Jedes erscheint mit Namen, Adresse, Anzahl der LEDs und Segmenten. Ein Gerät, das auf die
Suche nicht antwortet (ein anderes Teilnetz, ein Netzwerk, das mDNS sperrt), lässt sich unter **Auch
unter der Adresse** über seine Adresse hinzufügen. Von hier wird nichts an das Gerät gesendet.

Im Fenster Geräte lässt **WLED-LEDs** ein ganzes WLED-Gerät oder eines seiner Segmente zeigen, was
ein Gerät sendet: Farbe und Helligkeit, Blackout und Master eingeschlossen. ActCraft sendet über
das Echtzeit-Protokoll von WLED (UDP-Port 21324) und ändert keine Einstellung des Geräts; zwei
Sekunden nachdem ActCraft aufhört zu senden, kehrt es zu seinem eigenen Effekt zurück. Die
Helligkeit, die im Gerät eingestellt ist, gilt weiter.

Ein Streifen, der in WLED auf E1.31 (sACN) oder Art-Net eingestellt ist, funktioniert schon jetzt
als Gerät über einen Ausgang oben.

Die Presets, die auf einem Gerät gespeichert sind, stehen bei ihm. Eines unter **Seine Presets** wählen
und **Zur Show hinzufügen**: Es steht dann als „Gerät: Preset“ unter **WLED-Presets in dieser Show**,
wo **Abrufen** es ausprobiert. Ein Pad, eine Fernaktion, eine Controller-Taste oder ein DMX-Auslöser
ruft es mit **WLED-Preset abrufen** und dem Preset unter **Wirkt auf** ab, so läuft auf dem Gerät
sein eigener Effekt in seinem eigenen Takt. Auch ein Cue ruft es ab: im Fenster Presets unter
**Außerdem** beim Cue wählen („… abrufen“); die Licht-Cues eines Songs rufen es dann an ihrem Takt ab. Solange ein Gerät der Show an dieselben LEDs sendet,
gewinnt dessen Farbe.
