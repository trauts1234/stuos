use core::{fmt::{Debug, Display}, str::Split};

use alloc::{string::{String, ToString}, vec::Vec};
use thiserror::Error;

#[derive(Error, Debug, PartialEq, Eq)]
pub enum PathErr {
    #[error("path contains \0")]
    ContainsNullByte,
    #[error("path contains //")]
    ContainsEmptySegment,
}

#[derive(Error, Debug, PartialEq, Eq)]
pub enum AddSegmentErr {
    #[error("path contains \0")]
    ContainsNullByte,
    #[error("path contains /")]
    ContainsMultipleSegments,
}

#[derive(Error, Debug)]
pub enum ResolutionError {
    #[error("CWD was relative")]
    CwdWasRelative,
    #[error("CWD was unresolved")]
    CwdWasUnresolved,
    #[error("path tries to .. on the root directory")]
    TooManyDotDot
}

#[derive(Error, Debug)]
pub enum RemovePrefixError {
    #[error("Am not relative to parent")]
    NotRelative,
    #[error("Parent isn't absolute and resolved")]
    ParentNotAbsResolved,
    #[error("self isn't absolute and resolved")]
    SelfNotAbsResolved
}

#[derive(Clone)]
pub struct Path {
    /// there is never a leading /
    /// there is never a trailing /
    data: String,
    is_absolute: bool,
    is_resolved: bool
}

impl Path {
    //returns an absolute and resolved path to the root directory
    pub fn root() -> Self {
        Self { data: String::new(), is_absolute: true, is_resolved: true }
    }
    pub fn new(path: &str) -> Result<Self, PathErr> {
        if path == "" {
            return Err(PathErr::ContainsEmptySegment.into())
        }

        let is_absolute = path.starts_with("/");
        //strip leading and trailing slash
        let path = path.strip_prefix("/").unwrap_or(path);
        let path = path.strip_suffix('/').unwrap_or(path);

        if path.contains('\0') {
            return Err(PathErr::ContainsNullByte.into());
        }
        let mut is_resolved = true;
        if path != "" {
            for segment in path.split('/') {
                match segment {
                    "" => return Err(PathErr::ContainsEmptySegment.into()),
                    "." | ".." => {
                        is_resolved = false;
                    }
                    _ => {}
                }
            }
        }

        assert!(!path.starts_with('/'));
        assert!(!path.ends_with('/'));
        Ok(Self {
            data: path.to_string(),
            is_absolute,
            is_resolved,
        })
    }

    pub fn absolute(&self) -> bool {
        self.is_absolute
    }
    pub fn resolved(&self) -> bool {
        self.is_resolved
    }

    /// cwd should be absolute and resolved
    /// returns an absolute and resolved path
    pub fn resolve(self, cwd: &Self) -> Result<Self, ResolutionError> {
        let mut stack = Vec::new();

        if !cwd.is_absolute {
            return Err(ResolutionError::CwdWasRelative)
        }
        if !cwd.is_resolved {
            return Err(ResolutionError::CwdWasUnresolved)
        }

        if !self.is_absolute {
            stack.extend(cwd.into_iter());
        }

        for segment in &self {
            match segment {
                //blank string - error
                "" => {
                    unreachable!()
                },
                //current directory - do nothing
                "." => {},
                //parent - go up one
                ".." => {
                    if stack.pop().is_none() {
                        return Err(ResolutionError::TooManyDotDot)
                    }
                },
                //normal path segment
                x => {
                    stack.push(x);
                }
            }
        }

        assert!(
            !stack.iter().any(|x| x.contains('/') || *x == "")
        );
        Ok(Self {
            data: stack.join("/"),
            is_absolute: true,
            is_resolved: true,
        })
    }

    /// self and potential_parent should be absolute and resolved
    pub fn remove_prefix(&self, parent: &Self) -> Result<Self, RemovePrefixError> {
        if !(self.is_absolute && self.is_resolved) {
            return Err(RemovePrefixError::SelfNotAbsResolved)
        }
        if !(parent.is_absolute && parent.is_resolved) {
            return Err(RemovePrefixError::ParentNotAbsResolved)
        }
        
        self.data
        .strip_prefix(&parent.data)
        .map(|s| Path::new(s.strip_prefix('/').unwrap_or(s)).unwrap())
        .ok_or(RemovePrefixError::NotRelative)
    }

    pub fn add_segment<'a, T: Into<&'a str>>(self, new_segment: T) -> Result<Self, AddSegmentErr> {
        let new_segment = new_segment.into();
        if new_segment.contains("\0") {
            return Err(AddSegmentErr::ContainsNullByte)
        }
        if new_segment.contains("\\") {
            return Err(AddSegmentErr::ContainsMultipleSegments)
        }
        Ok(Self {
            data: self.data + new_segment,
            is_absolute: self.is_absolute,//if a path was absolute, adding a segment and it will remain so
            is_resolved: self.is_resolved && new_segment != ".." && new_segment != ".", //is only resolved if it was and the new component isn't a special . or ..
        })
    }
}

pub enum PathIter<'a> {
    Empty,
    Split(Split<'a, char>),
}

impl<'a> Iterator for PathIter<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            PathIter::Empty => None,
            PathIter::Split(iter) => iter.next(),
        }
    }
}

impl<'a> IntoIterator for &'a Path {
    type Item = &'a str;
    type IntoIter = PathIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        if self.data.is_empty() {
            PathIter::Empty
        } else {
            PathIter::Split(self.data.split('/'))
        }
    }
}

impl Display for Path {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if self.absolute() {
            write!(f, "/{}", self.data)
        } else {
            write!(f, "{}", self.data)
        }
    }
}

impl Debug for Path {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if self.is_resolved {
            write!(f, "(resolved)")?;
        } else {
            write!(f, "(unresolved)")?;
        }
        if self.is_absolute {
            write!(f, "/")?;
        }
        write!(f, "{}", self.data)
    }
}
