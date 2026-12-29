

pub trait UnderlyingDevice {
    type DiskOff;
    fn read_at(&self, destination: &mut [u8], offset: Self::DiskOff) -> bool;
    fn write_at(&self, src: &[u8], offset: Self::DiskOff) -> bool;
    fn disk_size_bytes(&self) -> Self::DiskOff;
}