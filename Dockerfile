# TacCare screens in a browser, for looking around and testing.
# No phone and no app shell: the screens answer from built-in demo data held in
# memory, which is what tests/ui uses. Nothing is saved; a reload starts over.
#   docker compose up --build    then open http://localhost:8471

FROM rust:1-bookworm AS build
# Tools built from source so the same file works on Intel and Apple Silicon Macs.
# trunk fetches its own wasm-opt: Debian's binaryen is too old and breaks the build.
RUN rustup target add wasm32-unknown-unknown \
 && cargo install --locked trunk@0.22.2 \
 && cargo install --locked wasm-bindgen-cli@0.2.130
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY ui ./ui
WORKDIR /src/ui
RUN trunk build --release

FROM nginx:1-alpine
COPY docker/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=build /src/dist /usr/share/nginx/html
EXPOSE 8471
