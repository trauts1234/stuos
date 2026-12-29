use crate::underlying_device::UnderlyingDevice;

pub struct StuFS<D, Diskoff>
where D: UnderlyingDevice<DiskOff = Diskoff>
{
    underlying_disk: D
}

impl<D, Diskoff> StuFS<D, Diskoff>
where D: UnderlyingDevice<DiskOff = Diskoff>
{

}

unsafe extern "C" fn stat_file(inode_num: VNodeData) -> stat {
    
}