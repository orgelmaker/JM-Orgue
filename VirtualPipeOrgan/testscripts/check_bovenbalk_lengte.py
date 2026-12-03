# -*- coding: utf-8 -*-
"""Bewaakt dat de bovenbalk in elke taal op één rij past (lengtebewaking).

De bovenbalk (ui/src/components/Header.svelte) toont maximaal vijf tabs, de
standknop en de knop voor luidsprekers of hoofdtelefoon. Dit script telt per taal de
tekens van die labels en faalt als een vertaling zoveel langer is dat de rij
waarschijnlijk niet meer past. Het meet GEEN pixels: dat vraagt een echt venster.
Het is een vangnet tegen een te lange vertaling, niet een bewijs van de indeling.

De tabgroep mag bij kleine vensters naar een tweede rij ombreken. De grens
bewaakt de zichtbare labels samen en ook de lengte van het langste label.

Gebruik: python testscripts/check_bovenbalk_lengte.py   (afsluitcode 1 bij een fout)
"""
import io
import json
import os
import sys

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")

TALEN = ["nl", "en", "fr", "de", "pl", "it", "es"]
# Labels die altijd zichtbaar in de bovenbalk staan (de organisatienaam en het
# merkteken zijn taalonafhankelijk). De profielknop toont één van de twee.
TABS = ["nav.orgel", "nav.orgel_instellingen", "nav.console_builder", "nav.organ_builder", "nav.algemene_instellingen"]
PROFIELKNOP = ["settings.audio_profile_headphones", "settings.audio_profile_speakers"]
MAX_TOTAAL = 104  # tabs, profielknop en standknop
MAX_LABEL = 28    # tekens, één label

BASIS = os.path.join(os.path.dirname(os.path.abspath(__file__)), os.pardir,
                     "ui", "src", "lib", "locales")


def haal(d, pad):
    for k in pad.split("."):
        d = d[k]
    return d


def main():
    fouten = []
    print("taal stand totaal  langste label")
    for taal in TALEN:
        with io.open(os.path.join(BASIS, taal + ".json"), encoding="utf-8") as f:
            d = json.load(f)
        labels = [haal(d, k) for k in TABS]
        profiel = max((haal(d, k) for k in PROFIELKNOP), key=len)
        standen = {
            "Pro": labels + [profiel, "Pro"],
            "Normaal": [haal(d, k) for k in ("nav.orgel", "interface_mode.basic", "interface_mode.normal")] + [profiel],
        }
        for stand, knoppen in standen.items():
            totaal = sum(len(x) for x in knoppen)
            langste = max(knoppen, key=len)
            print(f"{taal} {stand:6} {totaal:3}  {langste} ({len(langste)})")
            if totaal > MAX_TOTAAL:
                fouten.append(f"{taal} {stand}: {totaal} tekens (maximum {MAX_TOTAAL})")
            if len(langste) > MAX_LABEL:
                fouten.append(f"{taal} {stand}: '{langste}' is langer dan {MAX_LABEL} tekens")
    if fouten:
        print("\nTE LANG:")
        for f in fouten:
            print("  -", f)
        sys.exit(1)
    print("\nOK: de bovenbalk-labels blijven binnen de lengtegrens in alle %d talen." % len(TALEN))


if __name__ == "__main__":
    main()
