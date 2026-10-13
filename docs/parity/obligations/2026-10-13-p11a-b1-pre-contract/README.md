# P11a-B1-PRE backfire composition source-audit contract

The source audit of the successful cursed (backfire) wand zap composes the accepted seams on one public path: the post-charge cursed gate (zap.c:2647), the explosion text, d(post_spe+2,6) (rnd.c:173-188), the EQ03 half-physical losehp seam (zap.c:2612), a whole-item backfire retirement (zap.c:2613, useupall), the HE02 STR exercise (zap.c:2649) and one turn (ECMD_TIME, zap.c:2652).

[Contract and evidence record](unit.json) binds candidate v4 (sha256 `b28dbd31b56db5cfe6452c8ece9ae9b81d753a5e1ce050a85f05b38e08fcf2f7`), the audit (sha256 `88b5693f9f48e3b42100fc4c4d3d68633ab8d5c21aeac03fe450f4fb453e4aa7`) and the review chain (three rounds, per-file hashes in `units/P11a-B1-PRE/review/packet.json`).

Two decisions are recorded. The accepted LIFE finalizer is dust-only for charge<0 wands, so B1-PRE-API1 owns the whole-item backfire retirement over the existing whole-disposal machinery, with no dust. A BillError is never silently swallowed: a preflight refusal happens before any state change, and a post-damage failure is a typed inconsistency error.

Obligations are held to named owners: the zero-wrest backfire to P11a-C1-IN1 (which must widen the S0 preflight to zero-charge wands), returning lifesave, fatal-path in-use removal and death disclosure to UI03-zap-lifesave, rehumanize deaths to HE07-zap-rehumanize, zap_v3 to P11a-B1-V3, and the usage-fee draws to P11a-P1.

Implementation is authorized for nothing here. P11a-B1-PRE-API1 is registered audit_needed with its allowlist and fixtures F-B1PRE-01..16. Source bytes match the frozen 591-input digest `2076b61d7d1e23809fe8088fb8e37e711680622f94a476b59751836d115b0147`.
