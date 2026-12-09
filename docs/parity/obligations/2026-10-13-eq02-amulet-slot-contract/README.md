# Amulet-wear successor source-audit contract (EQ02-amulet-slot)

The source audit of the worn amulet slot (NetHack `16ff59115315917b93185d026aeefea06db9b0f4`) pins the minimal successor that the lifesave unit needs. The sim has an armor-only equipment model, so the amulet of life saving has no worn state today. The approved candidate adds one worn-amulet slot, wear and remove for the amulet of life saving only, a read-only `hero_is_lifesaved()` check for UI03, an owner admission amulet rule, and stale-reference reconcile. Every other amulet kind is refused at wear with no time and no state change, and its effects are owned by OB08-amulet-kinds.

[Contract and evidence record](unit.json) binds candidate v3 (sha256 `129d4ee886390d95be5857540ef38ceb4df44d9bb3dc13e2a48e418fc7ed1e61`), the audit (sha256 `eca3a3d1088cef256d7ce377cbf410b6217e99c03d7dc0160447ed3cbf942530`) and the review chain (two split-review rounds, per-file hashes in `units/EQ02-amulet-slot/review/packet.json`). The round-2 wording items were closed by controller verification.

Implementation is authorized for nothing here. EQ02-amulet-slot-API1 is registered audit_needed with its own 8-file allowlist and fixtures F-EQ02-01..13. UI03-zap-lifesave must require it accepted before its implementation.
