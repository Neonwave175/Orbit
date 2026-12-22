HOST ?= bhuvan@raspi.local
SDK  ?= aarch64-swift-linux-musl

deploy:
	echo("Welcome To The Rocket Factory")
	swift build -c release --swift-sdk $(SDK)
	rsync -avz $$(swift build -c release --swift-sdk $(SDK) --show-bin-path)/orbit $(HOST):~/LunaProject/Orbit

clean:
	swift package clean
