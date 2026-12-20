HOST ?= bhuvan@raspi.local
SDK  ?= aarch64-swift-linux-musl

deploy:
	swift build -c release --swift-sdk $(SDK)
	rsync -avz $$(swift build -c release --swift-sdk $(SDK) --show-bin-path)/orbit $(HOST):~/LunaProject/Orbit
