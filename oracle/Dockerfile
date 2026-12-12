# The PHP oracle: the PHP version recorded vectors and parity manifests come
# from. Recording and comparison only; never deployed. opis/json-schema's
# tests need ext/intl (idn_to_ascii()) and ext/bcmath. The committed vectors were
# recorded with ICU 78.3 (ORACLE_IMAGE, see scripts/record.sh); this image
# builds intl on Debian's ICU.
FROM php:8.4.27-cli-bookworm
RUN apt-get update && apt-get install -y --no-install-recommends libicu-dev \
    && docker-php-ext-install intl bcmath && rm -rf /var/lib/apt/lists/*

# /work is this repository (read-only); recorders load the package from
# /work/upstream/<package> (scripts/fetch-upstream.sh).
WORKDIR /work
ENTRYPOINT ["php", "-d", "display_errors=stderr"]
