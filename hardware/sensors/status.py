import os
import ssl
import time
import json

from pathlib import Path
from urllib.request import Request, urlopen
from urllib.error import HTTPError, URLError
from sensors.status import get_sensor_status


HEARTBEAT_INTERVAL = 5

TLS_DIR = Path.home() / ".config" / "thermopulse" / "tls"


def create_ssl_context():
    context = ssl.create_default_context(
        cafile=str(TLS_DIR / "ca.crt")
    )

    context.load_cert_chain(
        certfile=str(TLS_DIR / "device.crt"),
        keyfile=str(TLS_DIR / "device.key")
    )

    return context


def send_heartbeat(server_url, context, report):
    request = Request(
        url=f"{server_url}/heartbeat",
        data=json.dumps(report).encode("utf-8"),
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


def main():
    server_url = os.getenv(
        "THERMOPULSE_SERVER_URL", ""
    ).rstrip("/")

    if not server_url.startswith("https://"):
        raise SystemExit(
            "Configure a valid HTTPS server URL."
        )

    context = create_ssl_context()

    print("ThermoPulse heartbeat started.")

    try:
        while True:
            try:
                report = get_sensor_status()
                status = send_heartbeat(
                    server_url,
                    context,
                    report
                )

                if status == 204:
                    print(f"Heartbeat accepted: {report}")
                else:
                    print(f"Unexpected response: {status}")

            except HTTPError as error:
                print(f"Server error: {error.code}")
                error.close()

            except (URLError, OSError) as error:
                print(f"Connection error: {error}")

            time.sleep(HEARTBEAT_INTERVAL)

    except KeyboardInterrupt:
        print("\nHeartbeat stopped.")


if __name__ == "__main__":
    main()