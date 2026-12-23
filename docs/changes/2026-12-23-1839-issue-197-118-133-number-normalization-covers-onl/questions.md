# Questions for #197

The issue offers two fixes and does not pick one. Each changes what the user sees, and they touch different components, so the owner has to choose. Until then, the only new requirement is FR-CALLSCREEN-026 (numbers with an international prefix work with any default region), added to `docs/specifications/locator-call-screening/functional.md`.

1. **Which fix?**
   - (a) **Phone-number library in the locator** (e.g. Google's libphonenumber). It reads national numbers for every ISO 3166-1 region, with each region's real national lengths. Agents cannot add a dependency: you would add the entry to `apps/locator/gradle/libs.versions.toml` (and to the app module) on `main` first, and name the version. Only the locator changes. The APK gets bigger (the library's metadata is a few MB).
   - (b) **Limit the default regions.** The server rejects with `400` a `default_region` outside a fixed list (this changes FR-CALLPOLICY-007), the panel page says the region is not supported (this changes FR-CALLPANEL-033), and the locator keeps its own table, extended with the national lengths that are valid in each listed region. This changes the server and the locator. Policies already saved with another region stay as they are unless you say what should happen to them (question 3).
   - (c) **Keep the six regions, fix only the lengths**, and document that national numbers are read only in ES, FR, PT, GB, US and CA. With any other region, only numbers that have an international prefix are matched (FR-CALLSCREEN-026).

2. **Only for (b) or (c): which regions, and which national lengths in each?** Proposal: the current six, with GB accepting 9 and 10 national digits after the trunk `0` (e.g. `01632 960 001` and `016977 0123`), and 9 digits for ES, FR and PT, 10 for US and CA. Should any region be added (e.g. DE or IT, which have variable lengths)?

3. **Only for (b): policies already saved with an unsupported region.** (i) leave them saved, and the locator keeps treating national numbers as having no normalized form; (ii) the server reports them as region `ES` when it serves them; (iii) something else.

4. **When a national number cannot be normalized and the restriction is active**, should the call still be cut or rejected (today's behaviour, FR-CALLSCREEN-002/003, safer), or should the locator fall back to comparing its digits with the national part of the allowed numbers or contacts (so allowed contacts keep working, but two different numbers could match)? Default if you do not say: keep cutting and rejecting.
