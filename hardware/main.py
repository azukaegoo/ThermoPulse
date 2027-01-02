import os
import time
import json

from urllib.request import Request, urlopen
from urllib.error import HTTPError, URLError

from heartbeat import (
    create_ssl_context,
    send_heartbeat,
    HEARTBEAT_INTERVAL
)

from sensors.adc import ADS7830
from sensors.thermistor import read_environment


READING_INTERVAL = 2


def send_environment_reading(server_url, context, reading):

    request = Request(
        url=f"{server_url}/readings/environment",
        data=json.dumps(reading).encode("utf-8"),
        headers={
            "Content-Type": "application/json"
        },
        method="POST"
    )

    with urlopen(
            request,
            context=context,
            timeout=5
    ) as response:
        return response.status


def close_adc(adc):
    if adc is not None:
        try:
            adc.close()
        except OSError as error:
            print(f"ADC cleanup error: {error}")


def main():

    server_url = os.getenv(
        "THERMOPULSE_SERVER_URL", ""
    ).rstrip("/")

    if not server_url.startswith("https://"):
        raise SystemExit(
            "Configure a valid HTTPS server URL."
        )

    context = create_ssl_context()

    adc = None
    temperature_available = False

    next_reading = time.monotonic()
    next_heartbeat = time.monotonic()

    print("ThermoPulse hardware monitoring started.")

    try:
        while True:

            reading = None
            now = time.monotonic()

            # Collect environmental readings
            if now >= next_reading:
                next_reading = now + READING_INTERVAL

                try:
                    if adc is None:
                        adc = ADS7830()

                    reading = read_environment(adc)
                    temperature_available = True

                except (ValueError, OSError) as error:
                    temperature_available = False

                    print(f"Sensor error: {error}")

                    close_adc(adc)
                    adc = None

            # Send heartbeat
            if time.monotonic() >= next_heartbeat:

                next_heartbeat = (
                        time.monotonic() + HEARTBEAT_INTERVAL
                )

                report = {
                    "temperature": temperature_available,
                    "humidity": False,
                    "ecg": False
                }

                try:
                    status = send_heartbeat(
                        server_url, context, report
                    )

                    print(f"Heartbeat: {status}", flush=True)

                except HTTPError as error:
                    print(f"Heartbeat error: {error.code}")
                    error.close()

                except (URLError, OSError) as error:
                    print(f"Connection error: {error}")

            # Transmit environmental readings
            if reading is not None:

                try:
                    status = send_environment_reading(
                        server_url, context, reading
                    )

                    if status == 201:
                        print(
                            f"Reading stored: {reading}",
                            flush=True
                        )
                    else:
                        print(f"Unexpected response: {status}")

                except HTTPError as error:
                    if error.code == 409:
                        print("Reading not stored (409).")
                    else:
                        print(f"Reading error: {error.code}")

                    error.close()

                except (URLError, OSError) as error:
                    print(f"Connection error: {error}")

            time.sleep(0.1)

    except KeyboardInterrupt:
        print("\nMonitoring stopped.")

    finally:
        close_adc(adc)


if __name__ == "__main__":
    main()