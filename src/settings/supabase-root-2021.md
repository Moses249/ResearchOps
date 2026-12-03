# Supabase public CA

`supabase-root-2021.crt` contains only Supabase's public CA certificate, not a project credential or private key.

- Official dashboard source: https://github.com/supabase/supabase/blob/master/apps/studio/hooks/custom-content/custom-content.json (`ssl:certificate_url`, production environment).
- Download: https://supabase-downloads.s3-ap-southeast-1.amazonaws.com/prod/ssl/prod-ca-2021.crt
- DER SHA-256: `807025AD50D4ED219D2C9C7D299C004F824EB00CF7F65AFEF607D07B72E6CAFA`
- Expires: 2031-04-26.

The default applies only to project-pinned Supabase PostgreSQL connections, with `VerifyFull` certificate and hostname validation. A supplied CA file overrides it. Local PostgreSQL policy is unchanged. Vendor CA rotation requires checking the official dashboard source and updating this file and its fingerprint test; never disable peer verification to accommodate rotation.
