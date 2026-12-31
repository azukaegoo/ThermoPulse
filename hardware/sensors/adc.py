from smbus import SMBus


class ADS7830:
    def __init__(self, address=0x4B, bus_number=1):
        self.address = address
        self.bus = SMBus(bus_number)

    def read(self, channel=0):
        if not 0 <= channel <= 7:
            raise ValueError("Invalid ADC channel")

        command = 0x84 | (
                ((channel << 2 | channel >> 1) & 0x07) << 4
        )

        return self.bus.read_byte_data(
            self.address,
            command
        )

    def close(self):
        self.bus.close()