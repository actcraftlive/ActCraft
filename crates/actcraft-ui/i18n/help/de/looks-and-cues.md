# Licht: Presets, Cues, Effekte und Abläufe

Licht > Presets öffnet das Fenster für all das.

## Presets {#presets}

![Das Fenster Presets mit zwei Presets und einer Cue-Liste](presets.png)

Die Lampen einstellen (Fenster Geräte), dann einen Namen eingeben und **Preset speichern**. Ein
Druck auf ein Preset holt seine Stimmung zurück, sofort oder überblendet mit **Einblenden über**.

## Cue-Listen {#cue-lists}

Eine Cue-Liste spielt Stimmungen nacheinander ab:

1. **Cue-Liste hinzufügen**, dann **Cue hinzufügen** mit einem Preset, seiner Überblendung und,
   wenn es von selbst weitergehen soll, **Dann weiter nach** (Sekunden).
2. **Go** (oder Licht > Nächster Cue, ein Pad, ein Fußschalter) geht zum nächsten Cue.
   **Stopp** setzt die Liste an den Anfang zurück, stoppt, was ihre Cues gestartet haben, und macht
   ihre Lampen dunkel.
3. Die Liste neben einem Cue (anfangs **Nichts weiter**) lässt ihn außerdem einen Ablauf oder
   Effekt starten oder alle stoppen.

Der Reiter **Licht-Cues** eines Songs löst Cues an Takten des Songs aus, auf seiner Lichtspur.

Es hat immer nur ein Cue die Kontrolle. Ein Cue, der kommt, aus einer beliebigen Liste oder von
der Lichtspur des Songs, übernimmt vom Cue davor: Die andere Liste läuft nicht mehr von selbst
weiter, und Abläufe und Effekte, die der Cue davor gestartet hat, stoppen, außer der neue Cue
startet sie auch.

## Effekte {#effects}

Ein Effekt bewegt eine Gruppe von Lampen von selbst: ein Pulsieren, ein Kreis, ein Regenbogen.
Erst eine Gruppe speichern (**Gruppe speichern**), dann einen fertigen Effekt wählen. In Schlägen
folgt er dem Tempo des Songs.

## Abläufe: Animationen für Moving Heads {#sequences}

Ein Ablauf ist eine Folge von Stimmungen über die Zeit:

1. **Neuer Ablauf**: Namen eingeben und **Ablauf hinzufügen**.
2. Den Moving Head dorthin fahren, wo er hin soll, und seine Farbe einstellen, dann
   **Schritt aufnehmen**. Für jeden Schritt wiederholen.
3. Pro Schritt: **Länge** und **Übergang** (der Teil des Schritts, in dem er dorthin fährt; den
   Rest hält er).
4. **Läuft** immer wieder, einmal oder hin und zurück. **In Schlägen**: Die Längen zählen Schläge
   des Song-Klicks, so kann jeder Schlag oder Takt eine andere Stimmung sein.
5. **Start**, oder ein Cue startet ihn (die Liste neben dem Cue).

## Stöße: Nebel, Blitze {#hits}

Ein Stoß schaltet ein Preset kurz an, etwa eine Nebelmaschine für eine halbe Sekunde, außerhalb
der Cue-Listen. Ist seine Zeit um, gehen die Kanäle, die er gesetzt hat, zurück auf ihren Wert
von vorher. Ein Cue, der übernimmt, lässt einen Stoß in Ruhe.

1. Eine Gruppe nur mit der Nebelmaschine speichern (**Gruppe speichern**), die Nebelmaschine voll
   aufdrehen und ein Preset **Aus** dieser Gruppe speichern (**Preset speichern**). Ein Preset aus
   allen Geräten würde während des Stoßes jede Lampe setzen.
2. Unter **Stöße**: einen Namen, das Preset und **An für** (0,5 s), dann **Stoß hinzufügen**.
3. **Auslösen** löst ihn jetzt aus. Im Reiter **Licht-Cues** eines Songs den Stoß wählen und an
   einer Stelle **Stoß hier hinzufügen**: Der Song löst ihn aus, wenn die Wiedergabe dort ist.

Auch ein Pad, ein Fußschalter (Einstellungen > MIDI), eine Gamecontroller-Taste oder ein
Pultkanal kann einen Stoß auslösen: als Befehl **Stoß auslösen** wählen und den Stoß unter
**Wirkt auf**.

## Alles stoppen {#all-stop}

Das rote **Alles stoppen** oben im Fenster Presets (auch Licht > Alles stoppen, ein Pad oder ein
Fußschalter) stoppt jede Cue-Liste, jeden Ablauf und Effekt auf einmal, und jedes Gerät wird
dunkel. Moving Heads bleiben, wohin sie zeigen, nichts schwenkt herum. Go oder Start beginnt neu.

## Blackout, Einfrieren und Blind {#blackout}

**Blackout** macht alles dunkel, **Einfrieren** hält alles, wo es ist, **Blind** lässt dich
Stimmungen ändern und speichern, ohne dass das Publikum es sieht.
