use core::{borrow::Borrow, fmt, mem::MaybeUninit, ops::Deref};

use four_char_code::{fcc_format, four_char_code as fcc, FourCharCode};

use crate::{util, FromSMC, IntoSMC, OneDigit, Result, SMCError, UMax10, SMC};

const TYPE_FAN: FourCharCode = fcc!("{fds");

/// A single fan identified by its index.
#[derive(Clone, Copy)]
pub struct Fan {
    id: OneDigit,
    name: FanName,
}

/// Speed and management state of a fan.
pub struct FanInfo {
    fan: Fan,
    min_speed: f32,
    max_speed: f32,
    current_speed: f32,
    managed: bool,
}

impl Fan {
    /// Returns the fan index.
    #[inline]
    pub fn id(&self) -> OneDigit {
        self.id
    }

    /// Returns the fan name as a byte slice.
    #[inline]
    pub fn name(&self) -> &[u8] {
        &self.name
    }

    /// Returns the minimum speed of this fan.
    #[inline]
    pub fn min_speed(&self, smc: &SMC) -> Result<f32> {
        smc.get_fan_min_speed(self.id())
    }

    /// Returns the maximum speed of this fan.
    #[inline]
    pub fn max_speed(&self, smc: &SMC) -> Result<f32> {
        smc.get_fan_max_speed(self.id())
    }

    /// Returns the current speed of this fan.
    #[inline]
    pub fn current_speed(&self, smc: &SMC) -> Result<f32> {
        smc.get_fan_current_speed(self.id())
    }

    /// Returns whether the fan is under automatic control.
    #[inline]
    pub fn is_managed(&self, smc: &SMC) -> Result<bool> {
        is_managed(self, smc)
    }

    /// Returns the fan speed in RPM.
    pub fn rpm(&self, smc: &SMC) -> Result<f32> {
        Ok(rpm(self.current_speed(smc)?, self.min_speed(smc)?))
    }

    /// Sets whether this fan is under automatic (`true`) or manual (`false`) control.
    pub fn set_managed(&self, smc: &mut SMC, managed: bool) -> Result<()> {
        smc.fan_set_managed(self.id(), managed)
    }

    /// Returns the fan speed as a percentage of its range.
    pub fn percent(&self, smc: &SMC) -> Result<f32> {
        Ok(percent(
            self.current_speed(smc)?,
            self.min_speed(smc)?,
            self.max_speed(smc)?,
        ))
    }

    /// Sets the minimum speed of this fan.
    pub fn set_min_speed(&self, smc: &mut SMC, speed: f32) -> Result<()> {
        let max = self.max_speed(smc)?;
        set_min_speed(smc, self.id(), max, speed)
    }

    /// Sets the current speed of this fan.
    pub fn set_current_speed(&self, smc: &mut SMC, speed: f32) -> Result<()> {
        let min = self.min_speed(smc)?;
        let max = self.max_speed(smc)?;
        set_current_speed(smc, self.id(), min, max, speed)
    }

    /// Fetches all fan data and returns a [`FanInfo`].
    pub fn into_info(self, smc: &SMC) -> Result<FanInfo> {
        let min_speed = self.min_speed(smc)?;
        let max_speed = self.max_speed(smc)?;
        let current_speed = self.current_speed(smc)?;
        let managed = self.is_managed(smc)?;

        Ok(FanInfo {
            fan: self,
            min_speed,
            max_speed,
            current_speed,
            managed,
        })
    }
}

impl FanInfo {
    /// Returns the fan index.
    #[inline]
    pub fn id(&self) -> OneDigit {
        self.fan.id()
    }

    /// Returns the fan name as a byte slice.
    #[inline]
    pub fn name(&self) -> &[u8] {
        self.fan.name()
    }

    /// Returns the cached minimum speed.
    #[inline]
    pub fn min_speed(&self) -> f32 {
        self.min_speed
    }

    /// Returns the cached maximum speed.
    #[inline]
    pub fn max_speed(&self) -> f32 {
        self.max_speed
    }

    /// Returns the cached current speed.
    #[inline]
    pub fn current_speed(&self) -> f32 {
        self.current_speed
    }

    /// Returns whether the fan is under automatic control.
    #[inline]
    pub fn is_managed(&self) -> bool {
        self.managed
    }

    /// Returns the RPM calculated from cached speed values.
    #[inline]
    pub fn rpm(&self) -> f32 {
        rpm(self.current_speed(), self.min_speed())
    }

    /// Returns the fan speed as a percentage using cached min/max/current.
    #[inline]
    pub fn percent(&self) -> f32 {
        percent(self.current_speed(), self.min_speed(), self.max_speed())
    }

    /// Sets whether this fan is under automatic (`true`) or manual (`false`) control.
    #[inline]
    pub fn set_managed(&self, smc: &mut SMC, managed: bool) -> Result<()> {
        smc.fan_set_managed(self.id(), managed)
    }

    /// Sets the minimum speed of this fan.
    #[inline]
    pub fn set_min_speed(&self, smc: &mut SMC, speed: f32) -> Result<()> {
        set_min_speed(smc, self.id(), self.max_speed(), speed)
    }

    /// Sets the current speed of this fan.
    #[inline]
    pub fn set_current_speed(&self, smc: &mut SMC, speed: f32) -> Result<()> {
        set_current_speed(smc, self.id(), self.min_speed(), self.max_speed(), speed)
    }

    /// Consumes the info and returns the underlying [`Fan`].
    #[inline]
    pub fn into_fan(self) -> Fan {
        self.fan
    }

    /// Re-fetches all fan data from the SMC.
    pub fn refresh(&mut self, smc: &SMC) -> Result<()> {
        self.min_speed = smc.get_fan_min_speed(self.id())?;
        self.max_speed = smc.get_fan_max_speed(self.id())?;
        self.current_speed = smc.get_fan_current_speed(self.id())?;
        self.managed = smc.managed_fans()? & (1u16 << (*self.fan.id as u16)) == 0;

        Ok(())
    }
}

impl From<FanInfo> for Fan {
    #[inline]
    fn from(value: FanInfo) -> Self {
        value.into_fan()
    }
}

impl fmt::Debug for Fan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fan")
            .field("id", &self.id)
            .field("name", &self.name())
            .finish()
    }
}

impl fmt::Debug for FanInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FanInfo")
            .field("id", &self.id())
            .field("name", &self.name())
            .field("min_speed", &self.min_speed)
            .field("max_speed", &self.max_speed)
            .field("current_speed", &self.current_speed)
            .finish()
    }
}

// {fds type, the name of a fan
#[derive(Clone, Copy)]
struct FanName([u8; 32 - 4], usize);

impl FromSMC for FanName {
    fn from_smc(param: crate::SMCVal) -> Option<Self> {
        if param.r#type != TYPE_FAN || param.len() < 4 {
            return None;
        }

        unsafe {
            let b = param.data().get_unchecked(4..);
            let mut buf = MaybeUninit::<[u8; 32 - 4]>::uninit();
            let mut ptr = buf.as_mut_ptr().cast::<u8>();

            for c in b {
                if *c == 0 {
                    break;
                } else {
                    *ptr = *c;
                    ptr = ptr.add(1);
                }
            }
            let len = (ptr as usize) - (buf.as_mut_ptr().cast::<u8>() as usize);

            Some(FanName(buf.assume_init(), len))
        }
    }
}

impl Deref for FanName {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &Self::Target {
        unsafe { self.0.get_unchecked(..self.1) }
    }
}

impl AsRef<[u8]> for FanName {
    fn as_ref(&self) -> &[u8] {
        self
    }
}

impl Borrow<[u8]> for FanName {
    fn borrow(&self) -> &[u8] {
        self
    }
}

fn is_managed(fan: &Fan, smc: &SMC) -> Result<bool> {
    Ok(smc.managed_fans()? & (1u16 << (*fan.id as u16)) == 0)
}

fn rpm(current: f32, min: f32) -> f32 {
    let mut rpm = current - min;
    if rpm < 0.0 {
        rpm = 0.0;
    }
    rpm
}

/// Calculates fan speed as a percentage of the min-max range.
pub fn percent(current: f32, min: f32, max: f32) -> f32 {
    let rpm = current - min;
    let rpm = if rpm < 0.0 { 0.0 } else { rpm };

    rpm / (max - min) * 100.0
}

// hide safe initialization
mod __private {
    use crate::{util, IntoSMC};

    pub struct CheckedSpeed(f32);

    impl CheckedSpeed {
        #[inline]
        pub unsafe fn new_unchecked(value: f32) -> Self {
            Self(value)
        }
    }

    impl IntoSMC for CheckedSpeed {
        #[inline]
        fn into_smc(self, param: &mut crate::SMCVal) -> Option<()> {
            util::write_f32(self.0, param)
        }
    }
}
use __private::CheckedSpeed;

/// Writes the minimum speed for a fan to the SMC.
pub fn set_min_speed(smc: &mut SMC, id: OneDigit, max: f32, speed: f32) -> Result<()> {
    if speed <= 0.0 || speed > max {
        Err(SMCError::TryInto)
    } else {
        unsafe {
            smc.write_key(
                fcc_format!("F{}Mn", *id)?,
                CheckedSpeed::new_unchecked(speed),
            )
        }
    }
}

/// Writes the current/target speed for a fan to the SMC.
pub fn set_current_speed(
    smc: &mut SMC,
    id: OneDigit,
    min: f32,
    max: f32,
    speed: f32,
) -> Result<()> {
    if speed < min || speed > max {
        Err(SMCError::TryInto)
    } else {
        unsafe {
            smc.write_key(
                fcc_format!("F{}Tg", *id)?,
                CheckedSpeed::new_unchecked(speed),
            )
        }
    }
}

impl SMC {
    #[inline]
    fn _fans_len(&self) -> Result<UMax10> {
        self.read_key::<UMax10>(fcc!("FNum"))
    }

    /// Returns the number of fans.
    pub fn fans_len(&self) -> Result<usize> {
        self._fans_len().map(|n| *n as usize)
    }

    /// Returns the [`Fan`] for the given index.
    ///
    /// If the SMC exposes no `F{id}ID` key (Apple Silicon, some Intel models)
    /// the name falls back to `Fan {id}`.
    pub fn get_fan(&self, id: OneDigit) -> Result<Fan> {
        let key = fcc_format!("F{}ID", *id)?;
        match self.read_key::<FanName>(key) {
            Ok(name) => Ok(Fan { id, name }),
            Err(SMCError::KeyNotFound(_)) if (*id as usize) < self.fans_len()? => {
                let name = unsafe {
                    let mut buf = MaybeUninit::<[u8; 32 - 4]>::uninit();
                    let b = (*buf.as_mut_ptr()).as_mut_ptr();
                    *b = b'F';
                    *b.add(1) = b'a';
                    *b.add(2) = b'n';
                    *b.add(3) = b' ';
                    *b.add(4) = *id + b'0';
                    let buf = buf.assume_init();
                    FanName(buf, 5)
                };
                Ok(Fan { id, name })
            }
            Err(e) => Err(e),
        }
    }

    /// Returns the minimum speed of the fan at `id`.
    pub fn get_fan_min_speed(&self, id: OneDigit) -> Result<f32> {
        self.read_key(fcc_format!("F{}Mn", *id)?)
    }

    /// Returns the maximum speed of the fan at `id`.
    pub fn get_fan_max_speed(&self, id: OneDigit) -> Result<f32> {
        self.read_key(fcc_format!("F{}Mx", *id)?)
    }

    /// Returns the current speed of the fan at `id`.
    pub fn get_fan_current_speed(&self, id: OneDigit) -> Result<f32> {
        self.read_key(fcc_format!("F{}Ac", *id)?)
    }

    /// Returns a [`FanInfo`] snapshot for the fan at `id`.
    pub fn get_fan_info(&self, id: OneDigit) -> Result<FanInfo> {
        self.get_fan(id)?.into_info(self)
    }

    /// Returns an iterator over all fans.
    pub fn fans<'a>(&'a self) -> Result<Fans<'a>> {
        let len = *self._fans_len()?;
        Ok(Fans {
            smc: self,
            pos: 0,
            len,
        })
    }

    /// Returns an iterator over [`FanInfo`] snapshots.
    pub fn fan_infos<'a>(&'a self) -> Result<FanInfos<'a>> {
        Ok(FanInfos {
            inner: self.fans()?,
        })
    }

    /// Returns a bitmask of automatically managed fans.
    #[inline]
    pub fn managed_fans(&self) -> Result<u16> {
        self.read_key(fcc!("FS! "))
    }

    /// Sets whether fan `id` is under automatic (`true`) or manual (`false`) control.
    pub fn fan_set_managed(&mut self, id: OneDigit, managed: bool) -> Result<()> {
        let bitmask = self.managed_fans()?;
        let mask = 1u16 << (*id as u16);
        let new: u16 = if managed {
            bitmask & !mask
        } else {
            bitmask | mask
        };

        struct CheckedBitmask(u16);
        impl IntoSMC for CheckedBitmask {
            fn into_smc(self, param: &mut crate::SMCVal) -> Option<()> {
                util::write_u16(self.0, param)
            }
        }

        if bitmask != new {
            unsafe { self.write_key(fcc!("FS! "), CheckedBitmask(new)) }
        } else {
            Ok(())
        }
    }
}

/// Iterator over all fans.
pub struct Fans<'a> {
    smc: &'a SMC,
    pos: u8,
    len: u8,
}

/// Iterator over all fan info snapshots.
pub struct FanInfos<'a> {
    inner: Fans<'a>,
}

impl<'a> Fans<'a> {
    #[doc(hidden)]
    #[inline]
    pub fn smc(&self) -> &'a SMC {
        self.smc
    }
}

impl<'a> Iterator for Fans<'a> {
    type Item = Result<Fan>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.len > self.pos {
            let res = self
                .smc
                .get_fan(unsafe { OneDigit::new_unchecked(self.pos) });
            self.pos = if res.is_ok() { self.pos + 1 } else { self.len };
            Some(res)
        } else {
            None
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.len();
        (len, Some(len))
    }

    fn count(self) -> usize
    where
        Self: Sized,
    {
        self.len()
    }

    fn last(mut self) -> Option<Self::Item>
    where
        Self: Sized,
    {
        if self.len > self.pos {
            self.len = self.pos - 1;
        } else {
            return None;
        }
        self.next()
    }

    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        if n > u8::MAX as usize {
            self.pos = self.len;
            return None;
        }

        self.pos = if let Some(pos) = self.pos.checked_add(n as u8) {
            pos.min(self.len)
        } else {
            self.len
        };

        self.next()
    }
}

impl<'a> ExactSizeIterator for Fans<'a> {
    #[inline]
    fn len(&self) -> usize {
        (self.len - self.pos) as usize
    }
}

impl<'a> DoubleEndedIterator for Fans<'a> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.len > self.pos {
            let res = self
                .smc
                .get_fan(unsafe { OneDigit::new_unchecked(self.pos) });
            self.len = if res.is_ok() { self.len - 1 } else { self.pos };
            Some(res)
        } else {
            None
        }
    }

    fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
        if n > u8::MAX as usize {
            self.pos = self.len;
            return None;
        }

        self.len = if let Some(len) = self.len.checked_sub(n as u8) {
            len.max(self.pos)
        } else {
            self.pos
        };

        self.next_back()
    }
}

impl<'a> Iterator for FanInfos<'a> {
    type Item = Result<FanInfo>;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner
            .next()
            .map(|o| o.and_then(|fan| fan.into_info(self.inner.smc())))
    }

    fn last(self) -> Option<Self::Item>
    where
        Self: Sized,
    {
        let smc = self.inner.smc();
        self.inner
            .last()
            .map(|o| o.and_then(|fan| fan.into_info(smc)))
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }

    #[inline]
    fn count(self) -> usize
    where
        Self: Sized,
    {
        self.inner.count()
    }

    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        self.inner
            .nth(n)
            .map(|o| o.and_then(|fan| fan.into_info(self.inner.smc())))
    }
}

impl<'a> ExactSizeIterator for FanInfos<'a> {
    #[inline]
    fn len(&self) -> usize {
        self.inner.len()
    }
}

impl<'a> DoubleEndedIterator for FanInfos<'a> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.inner
            .next_back()
            .map(|o| o.and_then(|fan| fan.into_info(self.inner.smc())))
    }

    fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
        self.inner
            .nth_back(n)
            .map(|o| o.and_then(|fan| fan.into_info(self.inner.smc())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SMCVal, TYPE_FLAG};
    use four_char_code::FourCharCode;

    fn make_val(r#type: FourCharCode, data: &[u8]) -> SMCVal {
        let mut val = SMCVal {
            r#type,
            size: data.len(),
            data: [0; 32],
        };
        val.data[..data.len()].copy_from_slice(data);
        val
    }

    mod rpm {
        use super::*;

        #[test]
        fn normal() {
            assert_eq!(rpm(100.0, 50.0), 50.0);
        }

        #[test]
        fn current_equals_min() {
            assert_eq!(rpm(50.0, 50.0), 0.0);
        }

        #[test]
        fn current_below_min_clamps_to_zero() {
            assert_eq!(rpm(30.0, 50.0), 0.0);
        }

        #[test]
        fn both_zero() {
            assert_eq!(rpm(0.0, 0.0), 0.0);
        }

        #[test]
        fn current_zero_min_positive() {
            assert_eq!(rpm(0.0, 100.0), 0.0);
        }
    }

    mod percent_fn {
        use super::*;

        #[test]
        fn fifty_percent() {
            let p = percent(50.0, 0.0, 100.0);
            assert!((p - 50.0).abs() < f32::EPSILON);
        }

        #[test]
        fn zero_percent() {
            assert_eq!(percent(0.0, 0.0, 100.0), 0.0);
        }

        #[test]
        fn hundred_percent() {
            let p = percent(100.0, 0.0, 100.0);
            assert!((p - 100.0).abs() < f32::EPSILON);
        }

        #[test]
        fn above_hundred() {
            let p = percent(150.0, 0.0, 100.0);
            assert!((p - 150.0).abs() < f32::EPSILON);
        }

        #[test]
        fn current_below_min_clamps() {
            assert_eq!(percent(-10.0, 0.0, 100.0), 0.0);
        }

        #[test]
        fn non_zero_min() {
            let p = percent(75.0, 50.0, 100.0);
            assert!((p - 50.0).abs() < f32::EPSILON);
        }

        #[test]
        fn min_equals_max() {
            let p = percent(50.0, 50.0, 50.0);
            assert!(p.is_nan());
        }

        #[test]
        fn all_zero() {
            let p = percent(0.0, 0.0, 0.0);
            assert!(p.is_nan());
        }
    }

    mod fan_name {
        use super::*;

        #[test]
        fn valid_name() {
            let mut data = [0u8; 28 + 4];
            data[4..10].copy_from_slice(b"Fan 0\0");
            let v = make_val(TYPE_FAN, &data);
            let name = FanName::from_smc(v).unwrap();
            assert_eq!(&*name, b"Fan 0");
        }

        #[test]
        fn empty_name() {
            let mut data = [0u8; 28 + 4];
            data[4] = 0;
            let v = make_val(TYPE_FAN, &data);
            let name = FanName::from_smc(v).unwrap();
            assert_eq!(&*name, b"");
        }

        #[test]
        fn name_without_trailing_null() {
            let mut data = [0u8; 28 + 4];
            data[4..10].copy_from_slice(b"Fan 01");
            let v = make_val(TYPE_FAN, &data);
            let name = FanName::from_smc(v).unwrap();
            assert_eq!(&*name, b"Fan 01");
        }

        #[test]
        fn long_name() {
            let mut data = [0u8; 28 + 4];
            let name = b"Exhaust Fan Behind Monitor";
            data[4..4 + name.len()].copy_from_slice(name);
            let v = make_val(TYPE_FAN, &data);
            let fan_name = FanName::from_smc(v).unwrap();
            assert_eq!(&*fan_name, &name[..]);
        }

        #[test]
        fn wrong_type() {
            let data = [0u8; 28 + 4];
            let v = make_val(TYPE_FLAG, &data);
            assert!(FanName::from_smc(v).is_none());
        }

        #[test]
        fn too_short() {
            let v = make_val(TYPE_FAN, &[0, 0, 0]);
            assert!(FanName::from_smc(v).is_none());
        }
    }
}
