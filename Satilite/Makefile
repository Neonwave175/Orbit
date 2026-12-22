HOST ?= bhuvan@raspi.local
SDK  ?= aarch64-swift-linux-musl

deploy:
	@if command -v figlet >/dev/null && command -v lolcat >/dev/null; then \
		figlet -f slant "Orbit" | lolcat;\
	else \
		echo "== Orbit =="; \
	fi
	@echo "Welcome To The Rocket Factory"
	swift build -c release --swift-sdk $(SDK)
	rsync -avz $$(swift build -c release --swift-sdk $(SDK) --show-bin-path)/orbit $(HOST):~/LunaProject/Orbit

clean:
	@echo "Cleaning the trash in the factory"
	swift package clean
