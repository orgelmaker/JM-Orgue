# Schakelgeluiden en ruimtelijke galm in `JM-ACOUSTICS.json`

Vanaf 1.1.10 leest JM-Orgue een paar extra velden. Ze zijn allemaal optioneel en `schema_version` blijft 1: oudere
versies van de app slaan ze over. Zonder deze velden verandert er niets. De app leidt niets af uit namen, uit
`source_fields` of uit de herkomst van de set; wat een exporter weet of aanneemt, schrijft hij hier uitdrukkelijk op.

## Schakelaar bij een koppel of tremulant

In elk item van `sound_switches`:

```json
"target": { "kind": "coupler", "section": "Coupler003" }
"target": { "kind": "tremulant", "section": "Manual002" }
```

- `section` is de sectienaam in het `.organ`-bestand. Bij een tremulant is dat het klavier waarop hij werkt.
- Van `on_sound_ids` en `off_sound_ids` speelt de app de eerste opname zonder lus als klik.
- Een opname in `on_sound_ids` met een lus (`loop_regions_inclusive` niet leeg) loopt door zolang de tremulant aan staat.
- Een doel dat niet bestaat, geeft een regel in het logboek en blijft stil.

## Ruimtelijke galm

| Veld | Waarde |
|---|---|
| `mix_groups[].route` | `dry`, `front` of `rear`. Alleen `front` en `rear` sturen de galm; `dry` is ter informatie. |
| `mix_groups[].route_gain` | Niveau van de hele route, lineair. Zonder opgave 1. |
| `mix_groups[].inputs[].gain` | Niveau van een audiogroep in die route, lineair. Verplicht; samen met `route_gain` 0 tot 4. |
| `mix_groups[].inputs[].delay_left_ms`, `delay_right_ms` | Looptijd links en rechts, 0 tot 200 ms. Zonder opgave 0. |
| `impulse_responses[].wav.channel_roles` | Volgorde van de vier kanalen, bijvoorbeeld `LL,LR,RL,RR`: eerst de bron, dan de luisterkant. |
| `impulse_responses[].source_gain_db` | Niveau van de impulsrespons, −60 tot 12 dB. |

Voorwaarden:

- Alle routes `front` en `rear` gebruiken dezelfde impulsrespons: vier kanalen, hoogstens 30 seconden.
- Elke rank in `ranks` heeft een `audio_group_id`; pijpen zonder audiogroep blijven droog.
- Audiogroepen, klavieren en zwelkasten samen passen in 32 mengbussen.

Klopt er iets niet, dan speelt het orgel met de gewone galm en staat de reden bij de akoestische configuratie in de
instellingen. De droge opname verandert nooit. Voor en achter komen samen in de gewone stereo-uitgang.

De speler kan dit per orgel aan- en uitzetten. Schakelgeluiden staan voor een nieuw orgel aan, de ruimtelijke galm uit.

Proef: `testscripts/ruimte_van_set_background_test.py` maakt een klein orgel met al deze velden en meet de uitkomst.
